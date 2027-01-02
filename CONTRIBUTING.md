# Contributing

## Found a mistake?

I'm still learning as I write these notes, so I've probably got a few things wrong. If you spot an error in an article, a diagram or the code, please [open an issue](https://github.com/AdamuAbba/open-source-notes/issues/new). Typos count, and it's fine if you're not 100% sure. I'd like to fix it and learn from you.

It helps if you can tell me:

- which article and section it's in
- what looks wrong, and what you think it should say
- a link I can read to understand it better, such as a BIP, a BOLT or some docs
- for code, the command you ran and the output you got

Pull requests are welcome too. For anything bigger than a small fix, open an issue first so we can talk about it. Whatever you contribute is shared under the same [license](./LICENSE) as the rest of the repo.

## Commit messages

This part is mostly here so I remember how I like my commits. They follow the seven rules from [How to Write a Git Commit Message](https://cbea.ms/git-commit/#seven-rules) by [Chris Beams](https://github.com/cbeams):

1. Separate subject from body with a blank line
2. Limit the subject line to 50 characters
3. Capitalize the subject line
4. Do not end the subject line with a period
5. Use the imperative mood in the subject line
6. Wrap the body at 72 characters
7. Use the body to explain what and why vs. how

Keep each commit to one concern, and sign it off with `git commit -s`. Here's what that looks like:

```text
Drop "CLI" from the HD wallet app wording

The mini Rust project the article walks through is a plain binary, not
a CLI app with arguments or subcommands. Describe it as a "rust app"
in the objective bullets and the setup heading so the wording matches
what the reader actually builds.

Signed-off-by: Your Name <you@example.com>
```

Older commits start with a type such as `docs(payjoin):`. New ones don't.

## Branches and merging

Every change starts on its own branch from `main` and comes in through a pull request. Merge it with a merge commit titled `<PR title> (#<number>)` and an empty body, then delete the branch.
