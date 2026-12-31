# The beta channel

The beta is a signed Flatpak repository on GitHub Pages, installed from one fixed link:

<https://github.com/paolo-santucci/stesura/releases/download/beta/stesura-beta.flatpakref>

The file is in a release of GitHub because GitHub counts the downloads there and not on Pages. The first address of the file, <https://paolo-santucci.github.io/stesura/beta/stesura-beta.flatpakref>, still works and is not counted.

It is a test channel, not a release. The branch of the application in it is `beta`.

## How a build gets there

After a merge to `main` that changes the bundle, the workflow `Stesura Flatpak` builds and tests the bundle (job `sandbox`). Only when that passes, the job `publish-beta` signs the same bundle and replaces the published one with it (`flatpak/publish-beta.sh`). To publish without a merge, start the workflow by hand on `main`: `gh workflow run flatpak.yml --ref main`.

The channel holds the newest build only, so its size does not grow with the number of builds. An installation compares its build with the one published and takes the new one, whatever build it has. The job `beta-link` then puts the installation file in the release `beta`. The file is the same for every build, and is replaced only when its content changes, because GitHub starts the count of a replaced file again.

When merges follow each other closely, the run in progress finishes and publishes, and of those that wait only the newest runs. GitHub Pages may serve the previous build for some minutes after a publication.

## How many downloads

The workflow `Beta downloads` (`.github/workflows/beta-downloads.yml`) runs once a day and adds a row to [`downloads.csv`](https://github.com/paolo-santucci/stesura/blob/beta-downloads/downloads.csv) on the branch `beta-downloads`: the date, the total so far, the file and the number GitHub gives for it. The total goes on when the file is replaced. Downloads between the last row and the replacement are lost.

It counts downloads, not people and not installations: someone who downloads twice counts twice, `flatpak install --from` counts as a download, and automatic visitors may be in the number too. Updates are not counted. The present number, without waiting for the row of the day:

```sh
gh api repos/paolo-santucci/stesura/releases/tags/beta --jq '.assets[] | [.name, .download_count] | @tsv'
```

Do not delete the release `beta` or its tag: the link is in them.

## Beside the site of Stesura

GitHub Pages has one deployment for a repository, and each one replaces everything. So the job `publish-beta` builds the site of [`website/`](../website/README.md) and puts the channel next to it, in `beta/`, in one deployment. A second workflow that deploys to Pages would delete the beta. A merge that changes only the site also builds and publishes the bundle again: the installations take it as an ordinary update.

### The domain of the site

The site is meant for `stesura.paolosantucci.com`. The channel keeps the address that installations have saved, `https://paolo-santucci.github.io/stesura/beta/`: once the domain is set, GitHub redirects it to the same path on the domain, and Flatpak follows. `test_an_installation_follows_the_channel_to_a_custom_domain` in `tests/test_beta_channel.py` checks it with a local server.

Do the steps in this order (owner):

1. Merge the site, and wait for the run of `Stesura Flatpak` on `main`. The site is then at <https://paolo-santucci.github.io/stesura/>.
2. At the provider of the domain, add a DNS record: type `CNAME`, name `stesura`, value `paolo-santucci.github.io`. Check it with `dig stesura.paolosantucci.com +short`.
3. Only when it answers, write `stesura.paolosantucci.com` under **Custom domain** in the settings of the repository, [Pages](https://github.com/paolo-santucci/stesura/settings/pages), and save. In the other order GitHub redirects the beta to a name that does not exist yet, and updates fail until it does.
4. When the check of the certificate has finished, turn on **Enforce HTTPS** there. It can take up to a day.

A `CNAME` file in the site has no effect with a deployment from Actions: the setting is what counts.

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
