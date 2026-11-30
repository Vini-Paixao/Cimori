//! Windows' own share window for the shelf's files (mac-island 3.2's Share button, #7133): Nearby
//! sharing, Phone Link, Quick Share and the other targets.

use std::path::PathBuf;

/// The shelf's `file://` items still on the disk (one taken away from it meanwhile is left out).
pub fn share_paths(uris: &[String]) -> Vec<PathBuf> {
    uris.iter().filter_map(|uri| crate::clipboard::file_path(uri)).filter(|path| path.exists()).collect()
}

#[cfg(windows)]
pub use win::show;

#[cfg(windows)]
mod win {
    use std::cell::{Cell, RefCell};
    use std::path::PathBuf;
    use windows::core::{implement, Interface, Result, HSTRING};
    use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
    use windows::Foundation::Collections::{IIterable, IIterable_Impl, IIterator, IIterator_Impl};
    use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
    use windows::Storage::{IStorageItem, StorageFile};
    use windows::Win32::Foundation::{E_BOUNDS, HWND};
    use windows::Win32::UI::Shell::IDataTransferManagerInterop;

    /// The files as the share window reads them (WinRT wants an iterable; windows 0.58 has no stock one).
    #[implement(IIterable<IStorageItem>)]
    struct Items(Vec<IStorageItem>);

    impl IIterable_Impl<IStorageItem> for Items_Impl {
        fn First(&self) -> Result<IIterator<IStorageItem>> {
            Ok(Iter { items: self.0.clone(), at: Cell::new(0) }.into())
        }
    }

    #[implement(IIterator<IStorageItem>)]
    struct Iter {
        items: Vec<IStorageItem>,
        at: Cell<usize>,
    }

    impl IIterator_Impl<IStorageItem> for Iter_Impl {
        fn Current(&self) -> Result<IStorageItem> {
            self.items.get(self.at.get()).cloned().ok_or_else(|| E_BOUNDS.into())
        }
        fn HasCurrent(&self) -> Result<bool> {
            Ok(self.at.get() < self.items.len())
        }
        fn MoveNext(&self) -> Result<bool> {
            self.at.set((self.at.get() + 1).min(self.items.len()));
            self.HasCurrent()
        }
        fn GetMany(&self, items: &mut [Option<IStorageItem>]) -> Result<u32> {
            let mut n = 0;
            for slot in items.iter_mut() {
                let Some(item) = self.items.get(self.at.get()) else { break };
                *slot = Some(item.clone());
                self.at.set(self.at.get() + 1);
                n += 1;
            }
            Ok(n)
        }
    }

    thread_local! {
        /// The handler registered for the last share, taken off before the next one (one at a time).
        static LAST: RefCell<Option<(DataTransferManager, EventRegistrationToken)>> = const { RefCell::new(None) };
    }

    /// Opens Windows' share window over `hwnd` with `paths` (on the UI thread, which owns `hwnd`).
    pub fn show(hwnd: HWND, paths: Vec<PathBuf>, title: String) -> anyhow::Result<()> {
        unsafe {
            let interop = windows::core::factory::<DataTransferManager, IDataTransferManagerInterop>()?;
            let manager: DataTransferManager = interop.GetForWindow(hwnd)?;
            if let Some((old, token)) = LAST.with(|last| last.borrow_mut().take()) {
                let _ = old.RemoveDataRequested(token);
            }
            let handler = TypedEventHandler::<DataTransferManager, DataRequestedEventArgs>::new(move |_, args| {
                let Some(args) = args.as_ref() else { return Ok(()) };
                let data = args.Request()?.Data()?;
                data.Properties()?.SetTitle(&HSTRING::from(title.as_str()))?;
                // (Each file is looked up as Windows asks: a few milliseconds each.)
                let mut items = Vec::new();
                for path in &paths {
                    if let Ok(file) = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.get() {
                        items.push(file.cast::<IStorageItem>()?);
                    }
                }
                let items: IIterable<IStorageItem> = Items(items).into();
                data.SetStorageItemsReadOnly(&items)
            });
            let token = manager.DataRequested(&handler)?;
            LAST.with(|last| *last.borrow_mut() = Some((manager, token)));
            interop.ShowShareUIForWindow(hwnd)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_paths_skip_missing() {
        let dir = std::env::temp_dir().join("cimori-share-test");
        std::fs::create_dir_all(&dir).unwrap();
        let real = dir.join("a.txt");
        std::fs::write(&real, "x").unwrap();
        let uri = |p: &std::path::Path| reqwest::Url::from_file_path(p).unwrap().to_string();
        let got = share_paths(&[uri(&real), uri(&dir.join("sumiu.txt"))]);
        assert_eq!(got, vec![real]);
    }
}
