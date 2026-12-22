# Contributing

Thank you for your interest in contributing to the [iqlusion crates] repository!

[iqlusion crates]: https://github.com/iqlusioninc/crates

To contribute to this repository, here is all you need to do:

1. Review [CODE_OF_CONDUCT.md]
2. Fork the project on GitHub and create a commit adding yourself to [AUTHORS.md]
3. Create one or more additional commits including your contributions, then open
   a [pull request] along with the commit adding yourself to [AUTHORS.md].

[CODE_OF_CONDUCT.md]: https://github.com/iqlusioninc/crates/blob/main/CODE_OF_CONDUCT.md
[AUTHORS.md]: https://github.com/iqlusioninc/crates/blob/main/AUTHORS.md
[pull request]: https://help.github.com/articles/about-pull-requests/

## Code of Conduct

First, we please ask you to review the [CODE_OF_CONDUCT.md], as we would like to
make this a friendly, cordial, and harassment-free project where anyone can
contribute regardless of race, gender, or sexual orientation.

If you observe harassment which you do not think is being addressed, please
[contact us] and we will seek to remedy the situation.

[contact us]: mailto:oss@iqlusion.io

## Add Yourself to AUTHORS.md

Before we can accept a PR, we need you to add yourself to the [AUTHORS.md] file,
along with a statement that you are willing to license your contributions under
the terms of the [Apache License, Version 2.0] (included in this repository in
the toplevel [LICENSE] file).

[Apache License, Version 2.0]: https://www.apache.org/licenses/LICENSE-2.0
[LICENSE]: https://github.com/iqlusioninc/crates/blob/main/LICENSE

To do this, edit the [AUTHORS.md] file, inserting your name in the list of
contributors (in roughly alphabetical order by last name, preferably) along with
the name of the crate or crates you are contributing to.

Commit the [AUTHORS.md] file alone (i.e. do not modify other files in the same
commit, although it is fine to include this commit as part of your first PR to
the project), and use the following commit message:

```
AUTHORS.md: adding [MY GITHUB USERNAME] and licensing my contributions

I, [LEGAL NAME HERE], hereby agree to license all contributions I make
to this project under the terms of the Apache License, Version 2.0.
```

Please replace `[MY GITHUB USERNAME]` with the GitHub username you are sending
the PR from, including the `@` symbol (e.g. `@defunkt`), and also replacing
`[LEGAL NAME HERE]` with your full legal name.
[See this commit for an example](https://github.com/iqlusioninc/crates/commit/3f5e3d53c6960bd41e8b3832cea04ab47dae3cb9).

If you have concerns about including your legal name in this file but would
still like to contribute, please [contact us] and we can discuss other potential
arrangements.

## Publishing a crate

Merge the release into `main`, then push a new `<crate>/v<version>` tag at
that commit. The version must match the crate's manifest exactly, including
any prerelease suffix. Publish new versions of workspace dependencies first.

The [publish workflow](.github/workflows/publish.yml) tests the tagged crate
and runs `cargo publish --dry-run`. Only after both succeed does a separate
job request a short-lived crates.io token and publish that crate.
