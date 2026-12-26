//! Windows UI Automation (UIA) bridge for the native GPUI desktop window.
//!
//! GPUI 0.2.2 does not expose content-level accessibility nodes to Windows directly.
//! This module subclasses the window's `WM_GETOBJECT` handler to expose a live
//! `IRawElementProviderFragmentRoot` tree with names, roles, toggle/enabled states,
//! live status announcements, and invokable playback/navigation actions drained on
//! the GPUI thread.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A11yAction {
    PlayPause,
    Previous,
    Next,
    ToggleShuffle,
    CycleRepeat,
    ToggleMute,
    ToggleFavoriteCurrent,
    OpenHome,
    OpenSearch,
    OpenLibrary,
    OpenSettings,
    ToggleQueue,
    ToggleDevices,
    ToggleLyrics,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A11yRole {
    Text,
    Button,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct A11yNode {
    pub id: i32,
    pub automation_id: String,
    pub name: String,
    pub role: A11yRole,
    pub enabled: bool,
    pub toggle_state: Option<bool>,
    pub live_setting: Option<i32>, // 1 = Polite, 2 = Assertive
    pub action: Option<A11yAction>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct A11ySnapshot {
    pub window_title: String,
    pub status_text: String,
    pub status_is_error: bool,
    pub nodes: Vec<A11yNode>,
}

impl A11ySnapshot {
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        page_label: &str,
        now_playing: Option<(&str, &str)>,
        playing: bool,
        volume: u32,
        muted: bool,
        shuffle: bool,
        repeat: u8,
        current_favorite: bool,
        can_go_back: bool,
        status: &str,
        status_is_error: bool,
    ) -> Self {
        let has_track = now_playing.is_some();
        let now_text = match now_playing {
            Some((title, artist)) if !artist.is_empty() => format!(
                "{}: {title} by {artist}",
                if playing { "Playing" } else { "Paused" }
            ),
            Some((title, _)) => format!("{}: {title}", if playing { "Playing" } else { "Paused" }),
            None => "Nothing playing".to_owned(),
        };
        let repeat_label = match repeat {
            1 => "Repeat: All",
            2 => "Repeat: One",
            _ => "Repeat: Off",
        };
        let live_text = if status.is_empty() {
            String::new()
        } else {
            status.to_owned()
        };
        let nodes = vec![
            A11yNode {
                id: 1,
                automation_id: "muscx.status".into(),
                name: live_text.clone(),
                role: A11yRole::Text,
                enabled: true,
                toggle_state: None,
                live_setting: Some(if status_is_error { 2 } else { 1 }),
                action: None,
            },
            A11yNode {
                id: 2,
                automation_id: "muscx.page".into(),
                name: format!("Current view: {page_label}"),
                role: A11yRole::Text,
                enabled: true,
                toggle_state: None,
                live_setting: None,
                action: None,
            },
            A11yNode {
                id: 3,
                automation_id: "muscx.now_playing".into(),
                name: now_text,
                role: A11yRole::Text,
                enabled: true,
                toggle_state: None,
                live_setting: None,
                action: None,
            },
            A11yNode {
                id: 4,
                automation_id: "muscx.volume".into(),
                name: if muted {
                    format!("Volume {volume}%, muted")
                } else {
                    format!("Volume {volume}%")
                },
                role: A11yRole::Text,
                enabled: true,
                toggle_state: None,
                live_setting: None,
                action: None,
            },
            A11yNode {
                id: 10,
                automation_id: "muscx.nav.back".into(),
                name: "Back".into(),
                role: A11yRole::Button,
                enabled: can_go_back,
                toggle_state: None,
                live_setting: None,
                action: Some(A11yAction::Back),
            },
            A11yNode {
                id: 11,
                automation_id: "muscx.nav.home".into(),
                name: "Home".into(),
                role: A11yRole::Button,
                enabled: true,
                toggle_state: None,
                live_setting: None,
                action: Some(A11yAction::OpenHome),
            },
            A11yNode {
                id: 12,
                automation_id: "muscx.nav.search".into(),
                name: "Search".into(),
                role: A11yRole::Button,
                enabled: true,
                toggle_state: None,
                live_setting: None,
                action: Some(A11yAction::OpenSearch),
            },
            A11yNode {
                id: 13,
                automation_id: "muscx.nav.library".into(),
                name: "Library".into(),
                role: A11yRole::Button,
                enabled: true,
                toggle_state: None,
                live_setting: None,
                action: Some(A11yAction::OpenLibrary),
            },
            A11yNode {
                id: 14,
                automation_id: "muscx.nav.settings".into(),
                name: "Settings".into(),
                role: A11yRole::Button,
                enabled: true,
                toggle_state: None,
                live_setting: None,
                action: Some(A11yAction::OpenSettings),
            },
            A11yNode {
                id: 20,
                automation_id: "muscx.player.previous".into(),
                name: "Previous track".into(),
                role: A11yRole::Button,
                enabled: has_track,
                toggle_state: None,
                live_setting: None,
                action: Some(A11yAction::Previous),
            },
            A11yNode {
                id: 21,
                automation_id: "muscx.player.play_pause".into(),
                name: if playing { "Pause" } else { "Play" }.into(),
                role: A11yRole::Button,
                enabled: has_track,
                toggle_state: None,
                live_setting: None,
                action: Some(A11yAction::PlayPause),
            },
            A11yNode {
                id: 22,
                automation_id: "muscx.player.next".into(),
                name: "Next track".into(),
                role: A11yRole::Button,
                enabled: has_track,
                toggle_state: None,
                live_setting: None,
                action: Some(A11yAction::Next),
            },
            A11yNode {
                id: 23,
                automation_id: "muscx.player.shuffle".into(),
                name: "Shuffle".into(),
                role: A11yRole::Button,
                enabled: true,
                toggle_state: Some(shuffle),
                live_setting: None,
                action: Some(A11yAction::ToggleShuffle),
            },
            A11yNode {
                id: 24,
                automation_id: "muscx.player.repeat".into(),
                name: repeat_label.into(),
                role: A11yRole::Button,
                enabled: true,
                toggle_state: None,
                live_setting: None,
                action: Some(A11yAction::CycleRepeat),
            },
            A11yNode {
                id: 25,
                automation_id: "muscx.player.mute".into(),
                name: if muted { "Unmute" } else { "Mute" }.into(),
                role: A11yRole::Button,
                enabled: true,
                toggle_state: Some(muted),
                live_setting: None,
                action: Some(A11yAction::ToggleMute),
            },
            A11yNode {
                id: 26,
                automation_id: "muscx.player.favorite".into(),
                name: if current_favorite {
                    "Remove current track from favorites"
                } else {
                    "Add current track to favorites"
                }
                .into(),
                role: A11yRole::Button,
                enabled: has_track,
                toggle_state: Some(current_favorite),
                live_setting: None,
                action: Some(A11yAction::ToggleFavoriteCurrent),
            },
            A11yNode {
                id: 27,
                automation_id: "muscx.player.lyrics".into(),
                name: "Lyrics".into(),
                role: A11yRole::Button,
                enabled: true,
                toggle_state: None,
                live_setting: None,
                action: Some(A11yAction::ToggleLyrics),
            },
            A11yNode {
                id: 28,
                automation_id: "muscx.player.devices".into(),
                name: "Devices".into(),
                role: A11yRole::Button,
                enabled: true,
                toggle_state: None,
                live_setting: None,
                action: Some(A11yAction::ToggleDevices),
            },
            A11yNode {
                id: 29,
                automation_id: "muscx.player.queue".into(),
                name: "Queue".into(),
                role: A11yRole::Button,
                enabled: true,
                toggle_state: None,
                live_setting: None,
                action: Some(A11yAction::ToggleQueue),
            },
        ];
        Self {
            window_title: "muscx".to_owned(),
            status_text: live_text,
            status_is_error,
            nodes,
        }
    }
}

#[cfg(target_os = "windows")]
#[allow(non_upper_case_globals)]
mod platform {
    use super::{A11yAction, A11yNode, A11yRole, A11ySnapshot};
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex, OnceLock, mpsc},
    };
    use windows::{
        Win32::{
            Foundation::{HWND, LPARAM, RECT, WPARAM},
            System::{
                Com::SAFEARRAY,
                Ole::{SafeArrayCreateVector, SafeArrayPutElement},
                Variant::{VARIANT, VT_I4},
            },
            UI::{
                Accessibility::{
                    IInvokeProvider, IInvokeProvider_Impl, IRawElementProviderFragment,
                    IRawElementProviderFragment_Impl, IRawElementProviderFragmentRoot,
                    IRawElementProviderFragmentRoot_Impl, IRawElementProviderSimple,
                    IRawElementProviderSimple_Impl, IToggleProvider, IToggleProvider_Impl,
                    NavigateDirection, NavigateDirection_FirstChild, NavigateDirection_LastChild,
                    NavigateDirection_NextSibling, NavigateDirection_Parent,
                    NavigateDirection_PreviousSibling, ProviderOptions,
                    ProviderOptions_ServerSideProvider, ToggleState, ToggleState_Off,
                    ToggleState_On, UIA_AutomationIdPropertyId, UIA_ButtonControlTypeId,
                    UIA_ControlTypePropertyId, UIA_InvokePatternId, UIA_IsEnabledPropertyId,
                    UIA_IsKeyboardFocusablePropertyId, UIA_IsOffscreenPropertyId,
                    UIA_LiveRegionChangedEventId, UIA_LiveSettingPropertyId, UIA_NamePropertyId,
                    UIA_PATTERN_ID, UIA_PROPERTY_ID, UIA_TextControlTypeId, UIA_TogglePatternId,
                    UIA_ToggleToggleStatePropertyId, UIA_WindowControlTypeId,
                    UiaHostProviderFromHwnd, UiaRaiseAutomationEvent, UiaReturnRawElementProvider,
                    UiaRootObjectId,
                },
                WindowsAndMessaging::{
                    CallWindowProcW, GWLP_WNDPROC, GetWindowRect, SetWindowLongPtrW, WM_GETOBJECT,
                    WM_NCDESTROY, WNDPROC,
                },
            },
        },
        core::{BSTR, IUnknown, Interface, Result as WinResult, implement},
    };
    use windows_core::IUnknownImpl;

    struct HookEntry {
        old_wndproc: isize,
        shared: Arc<SharedState>,
    }

    // Stored by HWND integer value so WNDPROC can retrieve the provider without raw pointer lifetimes.
    static HOOKS: OnceLock<Mutex<HashMap<isize, HookEntry>>> = OnceLock::new();

    fn hooks() -> &'static Mutex<HashMap<isize, HookEntry>> {
        HOOKS.get_or_init(|| Mutex::new(HashMap::new()))
    }

    struct SharedState {
        hwnd: isize,
        snapshot: Mutex<A11ySnapshot>,
        actions: mpsc::SyncSender<A11yAction>,
    }

    impl SharedState {
        fn window_hwnd(&self) -> HWND {
            HWND(self.hwnd as *mut _)
        }

        fn root_rect(&self) -> windows::Win32::UI::Accessibility::UiaRect {
            let mut rect = RECT::default();
            let ok = unsafe { GetWindowRect(self.window_hwnd(), &mut rect) }.is_ok();
            if ok {
                windows::Win32::UI::Accessibility::UiaRect {
                    left: rect.left as f64,
                    top: rect.top as f64,
                    width: (rect.right - rect.left).max(1) as f64,
                    height: (rect.bottom - rect.top).max(1) as f64,
                }
            } else {
                windows::Win32::UI::Accessibility::UiaRect {
                    left: 0.,
                    top: 0.,
                    width: 1024.,
                    height: 680.,
                }
            }
        }

        fn node_rect(
            &self,
            index: usize,
            count: usize,
        ) -> windows::Win32::UI::Accessibility::UiaRect {
            let base = self.root_rect();
            let rows = count.max(1) as f64;
            let row_h = (base.height / rows).max(1.);
            windows::Win32::UI::Accessibility::UiaRect {
                left: base.left + 8.,
                top: base.top + row_h * index as f64,
                width: (base.width - 16.).max(1.),
                height: row_h,
            }
        }

        fn fragment_root(&self) -> WinResult<IRawElementProviderFragmentRoot> {
            let shared = hooks()
                .lock()
                .ok()
                .and_then(|map| map.get(&self.hwnd).map(|e| Arc::clone(&e.shared)))
                .ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
            Ok(RootProvider { shared }.into())
        }

        fn make_child(&self, shared: &Arc<Self>, id: i32) -> Option<IRawElementProviderFragment> {
            let exists = self
                .snapshot
                .lock()
                .ok()
                .is_some_and(|snap| snap.nodes.iter().any(|n| n.id == id));
            if !exists {
                return None;
            }
            let node: IRawElementProviderFragment = NodeProvider {
                shared: Arc::clone(shared),
                id,
            }
            .into();
            Some(node)
        }
    }

    unsafe fn make_runtime_id(hwnd: isize, id: i32) -> WinResult<*mut SAFEARRAY> {
        // UiaAppendRuntimeId = 3; guarantees uniqueness within the HWND provider tree.
        let arr = unsafe { SafeArrayCreateVector(VT_I4, 0, 3) };
        if arr.is_null() {
            return Err(windows::core::Error::from(
                windows::Win32::Foundation::E_OUTOFMEMORY,
            ));
        }
        let values: [i32; 3] = [3, (hwnd & 0x7fff_ffff) as i32, id];
        for (i, v) in values.iter().enumerate() {
            let idx = i as i32;
            unsafe {
                SafeArrayPutElement(arr, &idx, v as *const i32 as *const _)?;
            }
        }
        Ok(arr)
    }

    fn var_bstr(value: &str) -> VARIANT {
        VARIANT::from(BSTR::from(value))
    }

    fn var_i4(value: i32) -> VARIANT {
        VARIANT::from(value)
    }

    fn var_bool(value: bool) -> VARIANT {
        VARIANT::from(value)
    }

    #[implement(
        IRawElementProviderSimple,
        IRawElementProviderFragment,
        IRawElementProviderFragmentRoot
    )]
    struct RootProvider {
        shared: Arc<SharedState>,
    }

    impl IRawElementProviderSimple_Impl for RootProvider_Impl {
        fn ProviderOptions(&self) -> WinResult<ProviderOptions> {
            Ok(ProviderOptions_ServerSideProvider)
        }

        fn GetPatternProvider(&self, _patternid: UIA_PATTERN_ID) -> WinResult<IUnknown> {
            Err(windows::core::Error::empty())
        }

        fn GetPropertyValue(&self, propertyid: UIA_PROPERTY_ID) -> WinResult<VARIANT> {
            match propertyid {
                UIA_ControlTypePropertyId => Ok(var_i4(UIA_WindowControlTypeId.0)),
                UIA_NamePropertyId => {
                    let title = self
                        .shared
                        .snapshot
                        .lock()
                        .map(|s| s.window_title.clone())
                        .unwrap_or_else(|_| "muscx".into());
                    Ok(var_bstr(&title))
                }
                UIA_AutomationIdPropertyId => Ok(var_bstr("muscx.window")),
                UIA_IsEnabledPropertyId => Ok(var_bool(true)),
                UIA_IsOffscreenPropertyId => Ok(var_bool(false)),
                _ => Ok(VARIANT::default()),
            }
        }

        fn HostRawElementProvider(&self) -> WinResult<IRawElementProviderSimple> {
            unsafe { UiaHostProviderFromHwnd(self.shared.window_hwnd()) }
        }
    }

    impl IRawElementProviderFragment_Impl for RootProvider_Impl {
        fn Navigate(&self, direction: NavigateDirection) -> WinResult<IRawElementProviderFragment> {
            let child_id = {
                let snap = self
                    .shared
                    .snapshot
                    .lock()
                    .map_err(|_| windows::core::Error::empty())?;
                match direction {
                    NavigateDirection_FirstChild => snap.nodes.first().map(|n| n.id),
                    NavigateDirection_LastChild => snap.nodes.last().map(|n| n.id),
                    _ => None,
                }
            };
            child_id
                .and_then(|id| self.shared.make_child(&self.shared, id))
                .ok_or_else(windows::core::Error::empty)
        }

        fn GetRuntimeId(&self) -> WinResult<*mut SAFEARRAY> {
            unsafe { make_runtime_id(self.shared.hwnd, 0) }
        }

        fn BoundingRectangle(&self) -> WinResult<windows::Win32::UI::Accessibility::UiaRect> {
            Ok(self.shared.root_rect())
        }

        fn GetEmbeddedFragmentRoots(&self) -> WinResult<*mut SAFEARRAY> {
            Ok(std::ptr::null_mut())
        }

        fn SetFocus(&self) -> WinResult<()> {
            Ok(())
        }

        fn FragmentRoot(&self) -> WinResult<IRawElementProviderFragmentRoot> {
            self.shared.fragment_root()
        }
    }

    impl IRawElementProviderFragmentRoot_Impl for RootProvider_Impl {
        fn ElementProviderFromPoint(
            &self,
            _x: f64,
            _y: f64,
        ) -> WinResult<IRawElementProviderFragment> {
            Err(windows::core::Error::empty())
        }

        fn GetFocus(&self) -> WinResult<IRawElementProviderFragment> {
            Err(windows::core::Error::empty())
        }
    }

    #[implement(
        IRawElementProviderSimple,
        IRawElementProviderFragment,
        IInvokeProvider,
        IToggleProvider
    )]
    struct NodeProvider {
        shared: Arc<SharedState>,
        id: i32,
    }

    impl NodeProvider {
        fn current(&self) -> Option<(usize, usize, A11yNode)> {
            let snap = self.shared.snapshot.lock().ok()?;
            let idx = snap.nodes.iter().position(|n| n.id == self.id)?;
            Some((idx, snap.nodes.len(), snap.nodes[idx].clone()))
        }
    }

    impl IRawElementProviderSimple_Impl for NodeProvider_Impl {
        fn ProviderOptions(&self) -> WinResult<ProviderOptions> {
            Ok(ProviderOptions_ServerSideProvider)
        }

        fn GetPatternProvider(&self, patternid: UIA_PATTERN_ID) -> WinResult<IUnknown> {
            let Some((_, _, node)) = self.current() else {
                return Err(windows::core::Error::empty());
            };
            if patternid == UIA_InvokePatternId
                && node.action.is_some()
                && node.toggle_state.is_none()
            {
                let p: IInvokeProvider = self.to_interface();
                return p.cast();
            }
            if patternid == UIA_TogglePatternId && node.toggle_state.is_some() {
                let p: IToggleProvider = self.to_interface();
                return p.cast();
            }
            Err(windows::core::Error::empty())
        }

        fn GetPropertyValue(&self, propertyid: UIA_PROPERTY_ID) -> WinResult<VARIANT> {
            let Some((_, _, node)) = self.current() else {
                return Ok(VARIANT::default());
            };
            match propertyid {
                UIA_ControlTypePropertyId => Ok(var_i4(match node.role {
                    A11yRole::Button => UIA_ButtonControlTypeId.0,
                    A11yRole::Text => UIA_TextControlTypeId.0,
                })),
                UIA_NamePropertyId => Ok(var_bstr(&node.name)),
                UIA_AutomationIdPropertyId => Ok(var_bstr(&node.automation_id)),
                UIA_IsEnabledPropertyId => Ok(var_bool(node.enabled)),
                UIA_IsKeyboardFocusablePropertyId => {
                    Ok(var_bool(matches!(node.role, A11yRole::Button)))
                }
                UIA_IsOffscreenPropertyId => Ok(var_bool(false)),
                UIA_LiveSettingPropertyId => Ok(var_i4(node.live_setting.unwrap_or(0))),
                UIA_ToggleToggleStatePropertyId => Ok(match node.toggle_state {
                    Some(true) => var_i4(ToggleState_On.0),
                    Some(false) => var_i4(ToggleState_Off.0),
                    None => VARIANT::default(),
                }),
                _ => Ok(VARIANT::default()),
            }
        }

        fn HostRawElementProvider(&self) -> WinResult<IRawElementProviderSimple> {
            Err(windows::core::Error::empty())
        }
    }

    impl IRawElementProviderFragment_Impl for NodeProvider_Impl {
        fn Navigate(&self, direction: NavigateDirection) -> WinResult<IRawElementProviderFragment> {
            match direction {
                NavigateDirection_Parent => self
                    .shared
                    .fragment_root()
                    .and_then(|r| r.cast::<IRawElementProviderFragment>()),
                NavigateDirection_NextSibling | NavigateDirection_PreviousSibling => {
                    let target_id = {
                        let snap = self
                            .shared
                            .snapshot
                            .lock()
                            .map_err(|_| windows::core::Error::empty())?;
                        let idx = snap
                            .nodes
                            .iter()
                            .position(|n| n.id == self.id)
                            .ok_or_else(windows::core::Error::empty)?;
                        if direction == NavigateDirection_NextSibling {
                            snap.nodes.get(idx + 1).map(|n| n.id)
                        } else if idx > 0 {
                            snap.nodes.get(idx - 1).map(|n| n.id)
                        } else {
                            None
                        }
                    };
                    target_id
                        .and_then(|id| self.shared.make_child(&self.shared, id))
                        .ok_or_else(windows::core::Error::empty)
                }
                _ => Err(windows::core::Error::empty()),
            }
        }

        fn GetRuntimeId(&self) -> WinResult<*mut SAFEARRAY> {
            unsafe { make_runtime_id(self.shared.hwnd, self.id) }
        }

        fn BoundingRectangle(&self) -> WinResult<windows::Win32::UI::Accessibility::UiaRect> {
            let Some((idx, count, _)) = self.current() else {
                return Ok(self.shared.root_rect());
            };
            Ok(self.shared.node_rect(idx, count))
        }

        fn GetEmbeddedFragmentRoots(&self) -> WinResult<*mut SAFEARRAY> {
            Ok(std::ptr::null_mut())
        }

        fn SetFocus(&self) -> WinResult<()> {
            Ok(())
        }

        fn FragmentRoot(&self) -> WinResult<IRawElementProviderFragmentRoot> {
            self.shared.fragment_root()
        }
    }

    impl IInvokeProvider_Impl for NodeProvider_Impl {
        fn Invoke(&self) -> WinResult<()> {
            let Some((_, _, node)) = self.current() else {
                return Err(windows::core::Error::empty());
            };
            if node.enabled
                && let Some(action) = node.action
            {
                let _ = self.shared.actions.try_send(action);
            }
            Ok(())
        }
    }

    impl IToggleProvider_Impl for NodeProvider_Impl {
        fn Toggle(&self) -> WinResult<()> {
            let Some((_, _, node)) = self.current() else {
                return Err(windows::core::Error::empty());
            };
            if node.enabled
                && let Some(action) = node.action
            {
                let _ = self.shared.actions.try_send(action);
            }
            Ok(())
        }

        fn ToggleState(&self) -> WinResult<ToggleState> {
            let state = self
                .current()
                .and_then(|(_, _, n)| n.toggle_state)
                .unwrap_or(false);
            Ok(if state {
                ToggleState_On
            } else {
                ToggleState_Off
            })
        }
    }

    unsafe extern "system" fn uia_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        let key = hwnd.0 as isize;
        if msg == WM_GETOBJECT && lparam.0 as i32 == UiaRootObjectId {
            let shared = hooks()
                .lock()
                .ok()
                .and_then(|map| map.get(&key).map(|e| Arc::clone(&e.shared)));
            if let Some(shared) = shared {
                let root: IRawElementProviderSimple = RootProvider { shared }.into();
                return unsafe { UiaReturnRawElementProvider(hwnd, wparam, lparam, &root) };
            }
        }
        let old = if msg == WM_NCDESTROY {
            hooks().lock().ok().and_then(|mut map| {
                let entry = map.remove(&key)?;
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_WNDPROC, entry.old_wndproc);
                }
                Some(entry.old_wndproc)
            })
        } else {
            hooks()
                .lock()
                .ok()
                .and_then(|map| map.get(&key).map(|e| e.old_wndproc))
        };
        let proc_fn: WNDPROC = old.map(|p| unsafe { std::mem::transmute(p) });
        unsafe { CallWindowProcW(proc_fn, hwnd, msg, wparam, lparam) }
    }

    pub struct AccessibilityBridge {
        hwnd: isize,
        shared: Arc<SharedState>,
        events: mpsc::Receiver<A11yAction>,
        last_status: String,
    }

    impl AccessibilityBridge {
        pub fn new(window: &gpui::Window) -> anyhow::Result<Self> {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let raw = HasWindowHandle::window_handle(window)
                .map_err(|_| anyhow::anyhow!("Windows handle unavailable"))?;
            let RawWindowHandle::Win32(handle) = raw.as_raw() else {
                anyhow::bail!("Windows handle unavailable");
            };
            let hwnd_isize = handle.hwnd.get();
            let hwnd = HWND(hwnd_isize as *mut _);
            let (tx, events) = mpsc::sync_channel(32);
            let shared = Arc::new(SharedState {
                hwnd: hwnd_isize,
                snapshot: Mutex::new(A11ySnapshot::default()),
                actions: tx,
            });
            let old_wndproc =
                unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, uia_wndproc as *const () as isize) };
            if old_wndproc == 0 {
                anyhow::bail!("Could not install UI Automation window hook");
            }
            if let Ok(mut map) = hooks().lock() {
                map.insert(
                    hwnd_isize,
                    HookEntry {
                        old_wndproc,
                        shared: Arc::clone(&shared),
                    },
                );
            }
            Ok(Self {
                hwnd: hwnd_isize,
                shared,
                events,
                last_status: String::new(),
            })
        }

        pub fn drain(&self) -> Vec<A11yAction> {
            self.events.try_iter().collect()
        }

        pub fn update(&mut self, snapshot: A11ySnapshot) {
            let status_changed =
                !snapshot.status_text.is_empty() && snapshot.status_text != self.last_status;
            let new_status = snapshot.status_text.clone();
            if let Ok(mut current) = self.shared.snapshot.lock() {
                if *current == snapshot {
                    return;
                }
                *current = snapshot;
            }
            if status_changed {
                self.last_status = new_status;
                if let Some(child) = self.shared.make_child(&self.shared, 1)
                    && let Ok(simple) = child.cast::<IRawElementProviderSimple>()
                {
                    unsafe {
                        let _ = UiaRaiseAutomationEvent(&simple, UIA_LiveRegionChangedEventId);
                    }
                }
            } else if new_status.is_empty() {
                self.last_status.clear();
            }
        }
    }

    impl Drop for AccessibilityBridge {
        fn drop(&mut self) {
            if let Ok(mut map) = hooks().lock()
                && let Some(entry) = map.remove(&self.hwnd)
            {
                let hwnd = HWND(self.hwnd as *mut _);
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_WNDPROC, entry.old_wndproc);
                }
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub use platform::AccessibilityBridge;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_exposes_named_controls_and_states() {
        let snap = A11ySnapshot::build(
            "Home",
            Some(("Glass Harbor", "Tessa Ray")),
            true,
            75,
            false,
            true,
            2,
            true,
            true,
            "Added to queue",
            false,
        );
        assert_eq!(snap.status_text, "Added to queue");
        assert!(
            snap.nodes
                .iter()
                .any(|n| n.automation_id == "muscx.player.play_pause"
                    && n.name == "Pause"
                    && n.enabled)
        );
        assert!(
            snap.nodes
                .iter()
                .any(|n| n.automation_id == "muscx.player.shuffle" && n.toggle_state == Some(true))
        );
        assert!(
            snap.nodes
                .iter()
                .any(|n| n.automation_id == "muscx.player.repeat" && n.name == "Repeat: One")
        );
        assert!(snap.nodes.iter().any(|n| n.automation_id == "muscx.player.favorite" && n.toggle_state == Some(true)));
        assert!(
            snap.nodes
                .iter()
                .any(|n| n.automation_id == "muscx.now_playing"
                    && n.name == "Playing: Glass Harbor by Tessa Ray")
        );
    }

    #[test]
    fn empty_state_disables_track_actions() {
        let snap = A11ySnapshot::build(
            "Search", None, false, 50, true, false, 0, false, false, "", false,
        );
        let play = snap
            .nodes
            .iter()
            .find(|n| n.automation_id == "muscx.player.play_pause")
            .unwrap();
        let back = snap
            .nodes
            .iter()
            .find(|n| n.automation_id == "muscx.nav.back")
            .unwrap();
        let mute = snap
            .nodes
            .iter()
            .find(|n| n.automation_id == "muscx.player.mute")
            .unwrap();
        assert!(!play.enabled);
        assert!(!back.enabled);
        assert_eq!(mute.name, "Unmute");
        assert_eq!(mute.toggle_state, Some(true));
    }
}
