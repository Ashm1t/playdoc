//! Asks Windows UI Automation whether the thing that has focus is somewhere you can type.
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::UI::Accessibility::*;

pub fn is_text_field() -> bool {
    check().unwrap_or(false)
}

fn check() -> windows::core::Result<bool> {
    unsafe {
        // Returns an error-like code if this thread is already set up, which is fine.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let element = automation.GetFocusedElement()?;
        // Windows Terminal is typeable but does not describe itself as a text box.
        if element.CurrentClassName()?.to_string() == "TermControl" {
            return Ok(true);
        }
        let kind = element.CurrentControlType()?;
        let read_only = element
            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .and_then(|p| p.CurrentIsReadOnly())
            .map(|b| b.as_bool());
        Ok(match read_only {
            // Edit boxes count unless they say they are read-only.
            _ if kind == UIA_EditControlTypeId => !read_only.unwrap_or(false),
            // A "document" (web page, editor) counts only if it says it is writable.
            Ok(false) => kind == UIA_DocumentControlTypeId || kind == UIA_ComboBoxControlTypeId,
            _ => false,
        })
    }
}
