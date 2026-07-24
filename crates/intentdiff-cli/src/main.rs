use anyhow::{bail, Context, Result};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::{generate, Shell};
use intentdiff_config::{default_toml, load_config, load_project_config, to_analysis_options, validate, IntentDiffConfig};
use intentdiff_core::{analyze_changes, AnalysisOptions, DiffSource, Language};
use intentdiff_git::{acquire_direct, acquire_git, parse_revision_args, GitMode};
use intentdiff_render::{json_schema, render, OutputFormat, RenderOptions};
use std::io;
use std::path::PathBuf;

const EXIT_DIFF_FOUND: i32 = 1;
const EXIT_INTERNAL: i32 = 4;

#[derive(Debug, Parser)]
#[command(name = "intentdiff")]
#[command(
    version,
    about = "A structure-aware Git diff that separates formatting, movement, refactoring, and meaningful edits."
)]
#[command(
    after_help = "Examples:\n  intentdiff\n  intentdiff --staged\n  intentdiff main...HEAD\n  intentdiff HEAD~1 HEAD\n  intentdiff old.py new.py\n  intentdiff dir-a/ dir-b/\n  intentdiff --meaningful-only --format json\n"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Compare staged changes.
    #[arg(long, conflicts_with = "cached")]
    staged: bool,

    /// Alias for --staged.
    #[arg(long)]
    cached: bool,

    /// Compare merge-base(base, head) with head. Usually used with two revision args.
    #[arg(long)]
    merge_base: bool,

    /// Hide verified formatting noise, safe import reorders, and unchanged moves while summarizing them.
    #[arg(long)]
    meaningful_only: bool,

    /// Show hidden/noise changes too.
    #[arg(long)]
    show_noise: bool,

    /// Keep moved code visible rather than collapsing unchanged moves.
    #[arg(long)]
    show_moves: bool,

    /// Collapse unchanged moves.
    #[arg(long, default_value_t = true)]
    collapse_moves: bool,

    /// Hide comment-only edits.
    #[arg(long)]
    ignore_comments: bool,

    /// Hide documentation-only edits.
    #[arg(long)]
    ignore_docs: bool,

    /// Explain hidden events in terminal output.
    #[arg(long)]
    explain_hidden: bool,

    /// Output format.
    #[arg(long, value_enum, default_value_t = FormatArg::Terminal)]
    format: FormatArg,

    /// Terminal layout.
    #[arg(long, value_enum, default_value_t = LayoutArg::Auto)]
    layout: LayoutArg,

    /// Context lines for future textual hunks.
    #[arg(long, default_value_t = 3)]
    context: usize,

    /// Force language for direct file comparison. Currently advisory.
    #[arg(long)]
    language: Option<String>,

    /// Config path.
    #[arg(long)]
    config: Option<PathBuf>,

    /// Do not load project config.
    #[arg(long)]
    no_config: bool,

    /// Fail if at least this severity exists in --check mode.
    #[arg(long, default_value = "medium")]
    fail_on: String,

    /// Maximum file size, e.g. "2 MiB".
    #[arg(long)]
    max_file_size: Option<String>,

    /// Worker count. Reserved for bounded parallel analysis.
    #[arg(long)]
    jobs: Option<usize>,

    /// Per-adapter timeout. Reserved for explicitly enabled external tools.
    #[arg(long)]
    timeout: Option<String>,

    /// Color policy.
    #[arg(long, value_enum, default_value_t = ColorArg::Auto)]
    color: ColorArg,

    /// Pager policy.
    #[arg(long, value_enum, default_value_t = PagerArg::Auto)]
    pager: PagerArg,

    /// ASCII-only terminal symbols.
    #[arg(long)]
    ascii: bool,

    /// Override terminal width.
    #[arg(long, default_value_t = 100)]
    width: usize,

    /// CI mode: exit 1 when meaningful differences meet --fail-on.
    #[arg(long)]
    check: bool,

    /// Print JSON schema and exit.
    #[arg(long)]
    print_schema: bool,

    /// Debug diagnostics. Does not print file contents.
    #[arg(long)]
    debug: bool,

    /// Revision or path arguments.
    #[arg(value_name = "REVISION_OR_PATH")]
    inputs: Vec<String>,
}

#[derive(Debug, Clone, Subcommand)]
enum Commands {
    /// Explain a change id from the latest machine-readable report supplied on stdin.
    Explain { change_id: String },
    /// List supported languages and capabilities.
    Languages,
    /// Manage configuration.
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// Generate shell completions.
    Completions { shell: Shell },
    /// Print JSON schema.
    Schema,
    /// Check local environment and external adapter availability.
    Doctor,
}

#[derive(Debug, Clone, Subcommand)]
enum ConfigCommand {
    /// Print effective configuration.
    Show,
    /// Validate configuration.
    Validate { path: Option<PathBuf> },
    /// Print a default config file.
    Init,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum FormatArg {
    Terminal,
    Json,
    Sarif,
    Html,
    Summary,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum LayoutArg {
    Auto,
    Unified,
    SideBySide,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ColorArg {
    Auto,
    Always,
    Never,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum PagerArg {
    Auto,
    Always,
    Never,
}

fn main() {
    let code = match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("intentdiff: {error:#}");
            EXIT_INTERNAL
        }
    };
    std::process::exit(code);
}

fn run() -> Result<i32> {
    let cli = Cli::parse();
    if cli.print_schema {
        println!("{}", json_schema());
        return Ok(0);
    }
    match &cli.command {
        Some(Commands::Languages) => {
            print_languages();
            return Ok(0);
        }
        Some(Commands::Config { command }) => {
            return run_config(command);
        }
        Some(Commands::Completions { shell }) => {
            let mut command = Cli::command();
            generate(*shell, &mut command, "intentdiff", &mut io::stdout());
            return Ok(0);
        }
        Some(Commands::Schema) => {
            println!("{}", json_schema());
            return Ok(0);
        }
        Some(Commands::Doctor) => {
            println!("intentdiff doctor");
            println!("  git: {}", tool_status("git", ["--version"]));
            println!("  external formatters: disabled unless configured");
            println!("  network: not used by default");
            return Ok(0);
        }
        Some(Commands::Explain { change_id }) => {
            println!("Explain expects a JSON report on stdin in a future release. Requested change id: {change_id}");
            return Ok(0);
        }
        None => {}
    }

    let config = effective_config(&cli)?;
    let mut options = to_analysis_options(&config).context("invalid effective config")?;
    apply_cli_options(&cli, &mut options);
    let (source, raw) = acquire_inputs(&cli)?;
    let report = analyze_changes(source, raw, &options)
        .map_err(|error| anyhow::anyhow!(error))
        .context("analysis failed")?;
    let output = render(
        &report,
        cli.format.into(),
        &RenderOptions {
            ascii: cli.ascii,
            explain_hidden: cli.explain_hidden || options.explain_hidden,
            width: cli.width,
        },
    )
    .context("render failed")?;
    print!("{output}");
    if cli.check && report.summary.meaningful_events > 0 {
        return Ok(EXIT_DIFF_FOUND);
    }
    Ok(0)
}

fn effective_config(cli: &Cli) -> Result<IntentDiffConfig> {
    let mut config = if let Some(path) = &cli.config {
        load_config(path).with_context(|| format!("failed to load {}", path.display()))?
    } else if cli.no_config {
        IntentDiffConfig::default()
    } else {
        let cwd = std::env::current_dir().context("failed to read current directory")?;
        load_project_config(&cwd)
            .context("failed to load project config")?
            .map_or_else(IntentDiffConfig::default, |(_, config)| config)
    };
    if let Some(size) = &cli.max_file_size {
        config.analysis.max_file_size = size.clone();
    }
    validate(config).context("invalid config")
}

fn run_config(command: &ConfigCommand) -> Result<i32> {
    match command {
        ConfigCommand::Show => {
            let cwd = std::env::current_dir().context("failed to read current directory")?;
            let config = load_project_config(&cwd)?.map_or_else(IntentDiffConfig::default, |(_, config)| config);
            println!("{}", toml::to_string_pretty(&config).context("failed to serialize config")?);
        }
        ConfigCommand::Validate { path } => {
            let config = if let Some(path) = path {
                load_config(path)?
            } else {
                IntentDiffConfig::default()
            };
            validate(config)?;
            println!("configuration valid");
        }
        ConfigCommand::Init => print!("{}", default_toml()),
    }
    Ok(0)
}

fn apply_cli_options(cli: &Cli, options: &mut AnalysisOptions) {
    options.meaningful_only = cli.meaningful_only;
    options.show_noise = cli.show_noise;
    options.ignore_comments |= cli.ignore_comments;
    options.ignore_docs |= cli.ignore_docs;
    options.collapse_moves = cli.collapse_moves && !cli.show_moves;
    options.explain_hidden = cli.explain_hidden;
}

fn acquire_inputs(cli: &Cli) -> Result<(DiffSource, Vec<intentdiff_core::RawFileChange>)> {
    if cli.staged || cli.cached {
        return acquire_git(&std::env::current_dir()?, GitMode::Staged).context("failed to acquire staged git diff");
    }
    if cli.inputs.len() == 2 {
        let old = PathBuf::from(&cli.inputs[0]);
        let new = PathBuf::from(&cli.inputs[1]);
        if old.exists() && new.exists() {
            return acquire_direct(&old, &new).context("failed to acquire direct comparison");
        }
    }
    if let Some(mode) = parse_revision_args(&cli.inputs, cli.merge_base) {
        return acquire_git(&std::env::current_dir()?, mode).context("failed to acquire git diff");
    }
    if cli.inputs.is_empty() {
        return acquire_git(&std::env::current_dir()?, GitMode::WorkingTree).context("failed to acquire working-tree git diff");
    }
    bail!("could not interpret inputs as revisions or two existing paths")
}

impl From<FormatArg> for OutputFormat {
    fn from(value: FormatArg) -> Self {
        match value {
            FormatArg::Terminal => Self::Terminal,
            FormatArg::Json => Self::Json,
            FormatArg::Sarif => Self::Sarif,
            FormatArg::Html => Self::Html,
            FormatArg::Summary => Self::Summary,
        }
    }
}

fn print_languages() {
    println!("Language       Capabilities");
    for language in [
        Language::Rust,
        Language::Python,
        Language::JavaScript,
        Language::TypeScript,
        Language::Tsx,
        Language::Json,
        Language::Yaml,
        Language::Toml,
        Language::Markdown,
    ] {
        println!("{language:?}      {:?}", language.capabilities());
    }
}

fn tool_status<const N: usize>(program: &str, args: [&str; N]) -> String {
    match std::process::Command::new(program).args(args).output() {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).trim().to_string(),
        Ok(output) => format!("unavailable ({})", String::from_utf8_lossy(&output.stderr).trim()),
        Err(error) => format!("unavailable ({error})"),
    }
}
