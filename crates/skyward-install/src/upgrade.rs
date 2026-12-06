//! A newer build of Skyward, as its release publishes it: the raw image,
//! checked to be Skyward for this phone, and the recovery partitions it
//! goes into, those of the slot that starts next and of any other slot
//! that holds Skyward.

use crate::image;
use crate::package::PhoneCheck;
use anyhow::{Context, Result, ensure};
use skyward_vab::Slot;
use std::fs::File;
use std::io::Cursor;
use std::path::{Path, PathBuf};

const PARTITION: &str = "recovery";

/// The raw image at `path`, read whole.
pub fn read_image(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).with_context(|| format!("read {}", path.display()))
}

/// Check that `image` is Skyward, packed for the phone `codename` names.
pub fn check(image: &[u8], check: &PhoneCheck) -> Result<()> {
    let config = image::device_config(&mut Cursor::new(image))
        .context("look into the image")?
        .context("the image is not Skyward")?;
    let config =
        std::str::from_utf8(&config).context("the image's device configuration is not text")?;
    let names = skyward_config::names(config).context("read the image's device configuration")?;
    ensure!(
        names.iter().any(|name| check.knows(name)),
        "the image is Skyward for {}, not for {}",
        names.join(" or "),
        check.said()
    );
    Ok(())
}

/// The slots whose recovery partition, among the links in `dir`, the newer
/// build goes into, slot A first: `next`, the slot that starts next, and
/// any other whose partition holds Skyward now, any build of it.
pub fn slots(dir: &Path, next: Slot) -> Result<Vec<Slot>> {
    let mut slots = Vec::new();
    for slot in [Slot::A, Slot::B] {
        let path = image::device(dir, PARTITION, slot);
        let mut file = File::open(&path).with_context(|| format!("open {}", path.display()))?;
        image::drop_cache(&file)
            .with_context(|| format!("drop the cached pages of {}", path.display()))?;
        if slot == next
            || image::is_skyward(&mut file)
                .with_context(|| format!("look into {}", path.display()))?
        {
            slots.push(slot);
        }
    }
    Ok(slots)
}

/// Write `image` into the recovery partitions of `slots`, among the links
/// in `dir`, and read each back; `progress` hears the bytes so far, of all.
/// A read-only mark an update left on a partition comes off while it is
/// written and goes back after.
pub fn write(
    dir: &Path,
    image: &[u8],
    slots: &[Slot],
    progress: &mut dyn FnMut(u64, u64),
) -> Result<()> {
    let devices: Vec<PathBuf> = slots
        .iter()
        .map(|&slot| image::device(dir, PARTITION, slot))
        .collect();
    image::flash_unmarked(
        &mut Cursor::new(image),
        image.len() as u64,
        &devices,
        progress,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::samples::{recovery, skyward_for, skyward_named};

    #[test]
    fn the_released_image_is_read_as_is() {
        let image = skyward_for("ishtar");
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), &image).unwrap();
        assert_eq!(read_image(file.path()).unwrap(), image);
    }

    #[test]
    fn only_skyward_for_this_phone_goes_in() {
        let ishtar = PhoneCheck::Named(vec!["ishtar".into()]);
        assert!(check(&skyward_for("ishtar"), &ishtar).is_ok());
        let e = check(&skyward_for("nezha"), &ishtar).unwrap_err();
        assert_eq!(
            e.to_string(),
            "the image is Skyward for nezha, not for ishtar"
        );
        assert_eq!(
            check(&recovery(false), &ishtar).unwrap_err().to_string(),
            "the image is not Skyward"
        );
        assert!(
            check(&recovery(true), &ishtar).is_err(),
            "a device configuration that names no phone"
        );
    }

    #[test]
    fn an_image_is_for_a_phone_its_configuration_names_as_either_name() {
        let phone = PhoneCheck::Named(vec!["hummer".into(), "OP60EBL1".into()]);
        assert!(
            check(&skyward_for("hummer"), &phone).is_ok(),
            "the codename"
        );
        assert!(
            check(&skyward_named("OP60EBL1", &[]), &phone).is_ok(),
            "the model code the phone's build gives it"
        );
        assert!(
            check(
                &skyward_named("hummer", &["OP60EBL1"]),
                &PhoneCheck::Named(vec!["OP60EBL1".into()])
            )
            .is_ok(),
            "an image that names the phone otherwise"
        );
        assert!(
            check(&skyward_for("nezha"), &PhoneCheck::Unchecked).is_ok(),
            "a check the screen left out"
        );
    }

    /// Recovery partitions of `size` bytes holding `a` and `b`.
    fn partitions(a: &[u8], b: &[u8], size: usize) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, image) in [("recovery_a", a), ("recovery_b", b)] {
            let mut bytes = image.to_vec();
            bytes.resize(size, 0);
            std::fs::write(dir.path().join(name), bytes).unwrap();
        }
        dir
    }

    #[test]
    fn the_build_goes_where_the_phone_starts_next_and_where_skyward_is() {
        let (skyward, stock) = (skyward_for("ishtar"), recovery(false));
        let size = skyward.len().max(stock.len()) + 4096;
        assert_eq!(
            slots(partitions(&skyward, &stock, size).path(), Slot::A).unwrap(),
            [Slot::A]
        );
        assert_eq!(
            slots(partitions(&skyward, &skyward, size).path(), Slot::A).unwrap(),
            [Slot::A, Slot::B],
            "an older build in the other slot"
        );
        assert_eq!(
            slots(partitions(&stock, &skyward, size).path(), Slot::A).unwrap(),
            [Slot::A, Slot::B],
            "Skyward started without being flashed"
        );
        assert_eq!(
            slots(partitions(&stock, &stock, size).path(), Slot::B).unwrap(),
            [Slot::B]
        );
    }

    #[test]
    fn the_build_is_written_and_read_back() {
        let (older, newer, stock) = (recovery(true), skyward_for("ishtar"), recovery(false));
        let size = older.len().max(newer.len()) + 4096;
        let dir = partitions(&older, &stock, size);
        let mut told = Vec::new();
        write(dir.path(), &newer, &[Slot::A], &mut |done, total| {
            told.push((done, total))
        })
        .unwrap();
        let total = 2 * newer.len() as u64;
        assert_eq!(told.last(), Some(&(total, total)), "written and read back");
        assert_eq!(
            &std::fs::read(dir.path().join("recovery_a")).unwrap()[..newer.len()],
            &newer[..]
        );
        assert_eq!(
            &std::fs::read(dir.path().join("recovery_b")).unwrap()[..stock.len()],
            &stock[..],
            "the other slot left alone"
        );
    }
}
