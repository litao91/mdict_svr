use super::{Position, word_at};
use windows::Win32::{
    Foundation::POINT,
    Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint},
    System::{
        Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize, SAFEARRAY,
        },
        Ole::{
            SafeArrayDestroy, SafeArrayGetDim, SafeArrayGetElement, SafeArrayGetElemsize,
            SafeArrayGetLBound, SafeArrayGetUBound,
        },
    },
    UI::{
        Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationTextPattern, TextUnit_Word,
            UIA_EditControlTypeId, UIA_TextPatternId,
        },
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::GetCursorPos,
    },
};

pub fn allowed() -> bool {
    true
}

// The automation object must be released before uninitializing its COM apartment.
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

pub struct Reader {
    automation: IUIAutomation,
    _apartment: Apartment,
}

impl Reader {
    pub fn new() -> Option<Self> {
        // This instance is created, used and dropped on a dedicated polling thread.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
            let apartment = Apartment;
            let automation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            Some(Self {
                automation,
                _apartment: apartment,
            })
        }
    }

    pub fn pointer(&self) -> Option<(i32, i32)> {
        let mut pt = POINT::default();
        unsafe { GetCursorPos(&mut pt).ok()? };
        Some((pt.x, pt.y))
    }

    pub fn lookup(&self, (x, y): (i32, i32)) -> Option<(Position, String)> {
        let pt = POINT { x, y };
        unsafe {
            let mut element = self.automation.ElementFromPoint(pt).ok()?;
            let walker = self.automation.ControlViewWalker().ok()?;
            for _ in 0..6 {
                if element.CurrentProcessId().ok()? as u32 == std::process::id()
                    || element.CurrentIsPassword().ok()?.as_bool()
                    || element.CurrentControlType().ok()? == UIA_EditControlTypeId
                {
                    return None;
                }
                // A text leaf often delegates TextPattern to a document ancestor.
                if let Ok(pattern) =
                    element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                {
                    let range = pattern.RangeFromPoint(pt).ok()?;
                    range.ExpandToEnclosingUnit(TextUnit_Word).ok()?;
                    // RangeFromPoint can return the *nearest* text when over empty space.
                    let rects = Rects(range.GetBoundingRectangles().ok()?);
                    if !rects.contains(x as f64, y as f64)? {
                        return None;
                    }
                    let raw = range.GetText(130).ok()?.to_string();
                    let word = raw.trim();
                    if word.len() > 128 {
                        return None;
                    }
                    let start = word.find(char::is_alphabetic)?;
                    let text = word_at(word, start)?;
                    let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
                    let (mut dpi, mut vertical) = (96, 96);
                    GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut vertical).ok()?;
                    let scale = dpi as f32 / 96.;
                    let position = Position {
                        x: x as f32 / scale,
                        y: y as f32 / scale,
                        display: None,
                    };
                    return Some((position, text.to_owned()));
                }
                element = walker.GetParentElement(&element).ok()?;
            }
        }
        None
    }
}

struct Rects(*mut SAFEARRAY);
impl Drop for Rects {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = SafeArrayDestroy(self.0);
            }
        }
    }
}

impl Rects {
    fn contains(&self, x: f64, y: f64) -> Option<bool> {
        // UI Automation specifies an owned SAFEARRAY of four doubles per rectangle.
        unsafe {
            if self.0.is_null() || SafeArrayGetDim(self.0) != 1 || SafeArrayGetElemsize(self.0) != 8
            {
                return None;
            }
            let lo = SafeArrayGetLBound(self.0, 1).ok()?;
            let hi = SafeArrayGetUBound(self.0, 1).ok()?;
            for i in (lo..=hi).step_by(4) {
                let mut rect = [0f64; 4];
                for (n, dest) in rect.iter_mut().enumerate() {
                    SafeArrayGetElement(
                        self.0,
                        &i.checked_add(n as i32)?,
                        std::ptr::from_mut(dest).cast(),
                    )
                    .ok()?;
                }
                let [l, t, w, h] = rect;
                if x >= l && x < l + w && y >= t && y < t + h {
                    return Some(true);
                }
            }
        }
        Some(false)
    }
}
