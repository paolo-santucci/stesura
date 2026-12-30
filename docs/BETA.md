# The beta channel

The beta is a signed Flatpak repository on GitHub Pages, installed from one fixed link:

<https://paolo-santucci.github.io/stesura/beta/stesura-beta.flatpakref>

It is a test channel, not a release. The branch of the application in it is `beta`.

## How a build gets there

After a merge to `main` that changes the bundle, the workflow `Stesura Flatpak` builds and tests the bundle (job `sandbox`). Only when that passes, the job `publish-beta` signs the same bundle and replaces the published one with it (`flatpak/publish-beta.sh`). To publish without a merge, start the workflow by hand on `main`: `gh workflow run flatpak.yml --ref main`.

The channel holds the newest build only, so its size does not grow with the number of builds. An installation compares its build with the one published and takes the new one, whatever build it has. When merges follow each other closely, the run in progress finishes and publishes, and of those that wait only the newest runs. GitHub Pages may serve the previous build for some minutes after a publication.

## Beside a site of Stesura

The channel uses only `/stesura/beta/`; the rest of the address is free for a site. GitHub Pages has one deployment for a repository, and each one replaces everything. So a site must go out in the same job, `publish-beta`, copied into the folder `site` next to `beta`, with its sources in the `paths` of the workflow. A second workflow that deploys to Pages would delete the beta.

## Set up once (owner)

1. In the settings of the repository, [Pages](https://github.com/paolo-santucci/stesura/settings/pages), choose **GitHub Actions** as the source.
2. Create the signing key and store it as the Actions secret `FLATPAK_GPG_PRIVATE_KEY`:

   ```sh
   gpg --batch --passphrase '' --quick-generate-key "Stesura Beta" rsa4096 sign never
   gpg --armor --export-secret-keys "Stesura Beta" | gh secret set FLATPAK_GPG_PRIVATE_KEY --repo paolo-santucci/stesura
   ```

   Without `gh`, paste the output of the second `gpg` command in [a new Actions secret](https://github.com/paolo-santucci/stesura/settings/secrets/actions/new).

Keep a backup of the key. The link carries its public half, and an installation accepts only builds signed with the key it was installed with: if the key is lost or changed, everyone must uninstall the beta and install it again from the link. Until both steps are done, `publish-beta` fails and nothing is published.

## From an older test build

A build installed from a `.flatpak` file has no address to update from. Install the beta from the link once, then remove the old build:

```sh
flatpak uninstall --user io.github.paolo_santucci.Stesura//master
```

Do not add `--delete-data`: the two builds share the settings. The books are in your documents and are not touched. For a build with the older id `io.github.paolosantucci.Stesura`, see [install-test-build.md](testing/install-test-build.md).
