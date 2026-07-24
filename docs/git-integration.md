# Git integration

Supported commands:

```bash
intentdiff
intentdiff --staged
intentdiff --cached
intentdiff <commit>
intentdiff <commit>..<commit>
intentdiff <commit>...<commit>
intentdiff --merge-base main HEAD
```

The implementation invokes `git` with argument arrays. It does not parse human-formatted `git diff` hunks.
