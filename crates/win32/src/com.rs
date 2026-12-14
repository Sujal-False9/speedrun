//! Per-thread COM initialisation guard.

use std::marker::PhantomData;

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize};

/// Initialises COM (STA) on the current thread for as long as it lives.
///
/// If the thread already has COM in another apartment (`RPC_E_CHANGED_MODE`), COM is usable as is
/// and the guard does nothing on drop. Not `Send`: COM init is per thread.
pub(crate) struct ComGuard {
    owned: bool,
    _not_send: PhantomData<*const ()>,
}

impl ComGuard {
    pub(crate) fn new() -> Self {
        // SAFETY: no pointers are passed. S_OK and S_FALSE both need a matching CoUninitialize,
        // which Drop performs on this same thread (the guard is !Send).
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Self { owned: hr.is_ok(), _not_send: PhantomData }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: balances the successful CoInitializeEx in `new` on the same thread.
            unsafe { CoUninitialize() };
        }
    }
}
