use super::{Position, word_at};
use core_foundation::{
    base::{CFRange, CFType, CFTypeRef, TCFType},
    number::CFNumber,
    string::{CFString, CFStringRef},
};
use core_graphics::{
    display::CGDisplay,
    event::CGEvent,
    event_source::{CGEventSource, CGEventSourceStateID},
    geometry::CGPoint,
};
use std::{ffi::c_void, ptr};

// ApplicationServices represents AXUIElementRef and AXValueRef as Core Foundation objects.
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateSystemWide() -> CFTypeRef;
    fn AXUIElementCopyElementAtPosition(
        root: CFTypeRef,
        x: f32,
        y: f32,
        out: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementGetPid(element: CFTypeRef, pid: *mut i32) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: CFTypeRef,
        name: CFStringRef,
        out: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementCopyParameterizedAttributeValue(
        element: CFTypeRef,
        name: CFStringRef,
        param: CFTypeRef,
        out: *mut CFTypeRef,
    ) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> CFTypeRef;
    fn AXValueGetTypeID() -> usize;
    fn AXValueGetValue(value: CFTypeRef, kind: u32, out: *mut c_void) -> bool;
}
const POINT: u32 = 1;
const RANGE: u32 = 4;

pub fn allowed() -> bool {
    unsafe { AXIsProcessTrusted() }
}

// Only used with non-borrowed results of AX Create/Copy calls.
unsafe fn owned(raw: CFTypeRef) -> Option<CFType> {
    if raw.is_null() {
        return None;
    }
    Some(unsafe { CFType::wrap_under_create_rule(raw) })
}

fn attribute(element: &CFType, name: &str, param: Option<&CFType>) -> Option<CFType> {
    let key = CFString::new(name);
    let mut out = ptr::null();
    let el = element.as_CFTypeRef();
    unsafe {
        let err = match param {
            Some(v) => AXUIElementCopyParameterizedAttributeValue(
                el,
                key.as_concrete_TypeRef(),
                v.as_CFTypeRef(),
                &mut out,
            ),
            None => AXUIElementCopyAttributeValue(el, key.as_concrete_TypeRef(), &mut out),
        };
        if err != 0 {
            return None;
        }
        owned(out)
    }
}

pub struct Reader {
    root: CFType,
}

impl Reader {
    pub fn new() -> Option<Self> {
        Some(Self {
            root: unsafe { owned(AXUIElementCreateSystemWide())? },
        })
    }

    pub fn pointer(&self) -> Option<(i32, i32)> {
        let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()?;
        let p = CGEvent::new(source).ok()?.location();
        Some((p.x.floor() as i32, p.y.floor() as i32))
    }

    pub fn lookup(&self, (x, y): (i32, i32)) -> Option<(Position, String)> {
        let p = CGPoint::new(x as f64, y as f64);
        let mut raw = ptr::null();
        let mut pid = 0;
        let element = unsafe {
            if AXUIElementCopyElementAtPosition(
                self.root.as_CFTypeRef(),
                x as f32,
                y as f32,
                &mut raw,
            ) != 0
            {
                return None;
            }
            let el = owned(raw)?;
            if AXUIElementGetPid(raw, &mut pid) != 0 || pid as u32 == std::process::id() {
                return None;
            }
            el
        };
        let role = attribute(&element, "AXRole", None)?
            .downcast::<CFString>()?
            .to_string();
        if matches!(
            role.as_str(),
            "AXTextField" | "AXComboBox" | "AXSearchField"
        ) {
            return None;
        }
        if let Some(subrole) = attribute(&element, "AXSubrole", None)
            && subrole.downcast::<CFString>()? == "AXSecureTextField"
        {
            return None;
        }
        // Resolve the character, then request just enough surrounding UTF-16 text for one word.
        let pos = unsafe { owned(AXValueCreate(POINT, ptr::from_ref(&p).cast()))? };
        let hit = attribute(&element, "AXRangeForPosition", Some(&pos))?;
        let mut range = CFRange {
            location: 0,
            length: 0,
        };
        unsafe {
            if hit.type_of() != AXValueGetTypeID()
                || !AXValueGetValue(hit.as_CFTypeRef(), RANGE, ptr::from_mut(&mut range).cast())
            {
                return None;
            }
        }
        let count: isize = attribute(&element, "AXNumberOfCharacters", None)?
            .downcast::<CFNumber>()?
            .to_i64()?
            .try_into()
            .ok()?;
        let at = range.location;
        if at < 0 || at >= count || range.length == 0 {
            return None;
        }
        let start = (at - 64).max(0);
        let end = at.saturating_add(65).min(count);
        let slice = CFRange {
            location: start,
            length: end - start,
        };
        let param = unsafe { owned(AXValueCreate(RANGE, ptr::from_ref(&slice).cast()))? };
        let text = attribute(&element, "AXStringForRange", Some(&param))?
            .downcast::<CFString>()?
            .to_string();
        let mut offset = 0;
        let (byte, _) = text.char_indices().find(|(_, ch)| {
            offset += ch.len_utf16();
            offset > (at - start) as usize
        })?;
        let word = word_at(&text, byte)?;
        // GPUI uses positions relative to the selected NSScreen.
        for id in CGDisplay::active_displays().ok()? {
            let bounds = CGDisplay::new(id).bounds();
            let dx = p.x - bounds.origin.x;
            let dy = p.y - bounds.origin.y;
            if dx >= 0. && dy >= 0. && dx < bounds.size.width && dy < bounds.size.height {
                return Some((
                    Position {
                        x: dx as f32,
                        y: dy as f32,
                        display: Some(id.into()),
                    },
                    word.to_owned(),
                ));
            }
        }
        None
    }
}
