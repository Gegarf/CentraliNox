pub(crate) mod install;

#[cfg(any(windows, test))]
use std::io;
use std::time::Duration;

use serde::Deserialize;

const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/Gegarf/CentraliNox/releases/latest";

#[derive(Deserialize)]
pub(crate) struct GitHubRelease {
    tag_name: String,
    assets: Vec<GitHubReleaseAsset>,
}

#[derive(Deserialize)]
pub(crate) struct GitHubReleaseAsset {
    name: String,
    state: String,
    browser_download_url: String,
}

#[derive(Clone)]
pub(crate) struct AvailableUpdate {
    pub(crate) version: semver::Version,
    pub(crate) download_url: String,
    pub(crate) checksum_url: String,
}

pub(crate) enum ReleaseAvailability {
    UpToDate,
    Pending(semver::Version),
    Available(AvailableUpdate),
}

pub(crate) fn check_latest_release() -> Result<ReleaseAvailability, String> {
    let release = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(10))
        .build()
        .get(LATEST_RELEASE_URL)
        .set(
            "User-Agent",
            concat!("CentraliNox/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|error| error.to_string())?
        .into_json::<GitHubRelease>()
        .map_err(|error| error.to_string())?;

    let current = semver::Version::parse(env!("CARGO_PKG_VERSION"))
        .expect("la version définie dans Cargo.toml doit être valide");
    release_update(release, &current)
}

fn release_update(
    release: GitHubRelease,
    current: &semver::Version,
) -> Result<ReleaseAvailability, String> {
    let latest = semver::Version::parse(release.tag_name.trim_start_matches('v'))
        .map_err(|error| format!("version publiée invalide : {error}"))?;
    if &latest <= current {
        return Ok(ReleaseAvailability::UpToDate);
    }

    let asset_url = |name: &str| {
        release
            .assets
            .iter()
            .find(|asset| asset.name == name && asset.state == "uploaded")
            .map(|asset| asset.browser_download_url.clone())
    };
    match (
        asset_url("CentraliNox.exe"),
        asset_url("CentraliNox.exe.sha256"),
    ) {
        (Some(download_url), Some(checksum_url)) => {
            Ok(ReleaseAvailability::Available(AvailableUpdate {
                version: latest,
                download_url,
                checksum_url,
            }))
        }
        _ => Ok(ReleaseAvailability::Pending(latest)),
    }
}

#[cfg(any(windows, test))]
pub(crate) fn parse_checksum(contents: &str) -> Result<&str, String> {
    let checksum = contents.trim_start_matches('\u{feff}').trim();
    if checksum.len() == 64 && checksum.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Ok(checksum)
    } else {
        Err("le fichier d’empreinte SHA-256 est invalide".to_owned())
    }
}

#[cfg(any(windows, test))]
pub(crate) fn verify_checksum(mut file: impl io::Read, expected: &str) -> Result<(), String> {
    use sha2::{Digest, Sha256};

    let mut hasher = Sha256::new();
    io::copy(&mut file, &mut hasher).map_err(|error| format!("lecture du fichier : {error}"))?;
    if format!("{:x}", hasher.finalize()).eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err("l’empreinte SHA-256 du fichier téléchargé ne correspond pas".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_sha256_before_installing() -> Result<(), String> {
        let expected =
            parse_checksum("BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD\r\n")?;
        verify_checksum(&b"abc"[..], expected)?;
        assert!(verify_checksum(&b"changed"[..], expected).is_err());
        assert!(parse_checksum("").is_err());
        assert!(parse_checksum("incorrect").is_err());
        Ok(())
    }

    fn github_asset(name: &str, state: &str) -> GitHubReleaseAsset {
        GitHubReleaseAsset {
            name: name.to_owned(),
            state: state.to_owned(),
            browser_download_url: format!("https://example.test/{name}"),
        }
    }

    #[test]
    fn waits_for_both_published_update_assets() {
        let current = semver::Version::new(2, 0, 0);
        let latest = semver::Version::new(2, 0, 1);
        for assets in [
            vec![],
            vec![github_asset("CentraliNox.exe", "uploaded")],
            vec![github_asset("CentraliNox.exe.sha256", "uploaded")],
            vec![
                github_asset("CentraliNox.exe", "uploaded"),
                github_asset("CentraliNox.exe.sha256", "starter"),
            ],
        ] {
            let release = GitHubRelease {
                tag_name: "v2.0.1".to_owned(),
                assets,
            };
            assert!(matches!(
                release_update(release, &current),
                Ok(ReleaseAvailability::Pending(version)) if version == latest,
            ));
        }

        let release = GitHubRelease {
            tag_name: "v2.0.1".to_owned(),
            assets: vec![
                github_asset("CentraliNox.exe", "uploaded"),
                github_asset("CentraliNox.exe.sha256", "uploaded"),
            ],
        };
        assert!(matches!(
            release_update(release, &current),
            Ok(ReleaseAvailability::Available(update)) if update.version == latest,
        ));
    }

    #[test]
    fn does_not_report_an_incomplete_publication_for_the_current_version() {
        let release = GitHubRelease {
            tag_name: "v2.0.0".to_owned(),
            assets: vec![],
        };
        assert!(matches!(
            release_update(release, &semver::Version::new(2, 0, 0)),
            Ok(ReleaseAvailability::UpToDate),
        ));
    }
}
