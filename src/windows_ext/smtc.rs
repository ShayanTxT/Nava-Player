use windows::core::{IInspectable_Vtbl, Interface, GUID, HSTRING};
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
    SystemMediaTransportControlsTimelineProperties,
};
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::WinRT::{RoGetActivationFactory, RoInitialize, RO_INIT_SINGLETHREADED};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[repr(C)]
#[allow(non_snake_case)]
pub struct ISystemMediaTransportControlsInterop_Vtbl {
    base__: IInspectable_Vtbl,
    GetForWindow: unsafe extern "system" fn(
        this: *mut core::ffi::c_void,
        app_window: HWND,
        riid: *const GUID,
        media_transport_controls: *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}

windows_core::imp::define_interface!(
    ISystemMediaTransportControlsInterop,
    ISystemMediaTransportControlsInterop_Vtbl,
    0xddb0472d_c911_4a1f_86d9_dc3d71a95f5a
);

impl ISystemMediaTransportControlsInterop {
    unsafe fn get_for_window(&self, hwnd: HWND, riid: &GUID) -> Option<*mut core::ffi::c_void> {
        let mut raw = std::ptr::null_mut();
        let hr = (self.vtable().GetForWindow)(self.as_raw(), hwnd, riid, &mut raw);
        if hr.is_ok() && !raw.is_null() {
            Some(raw)
        } else {
            None
        }
    }
}

pub const WM_APP_SMTC: u32 = 0x8000 + 21;
pub const SMTC_CMD_PLAY: usize = 1;
pub const SMTC_CMD_PAUSE: usize = 2;
pub const SMTC_CMD_NEXT: usize = 3;
pub const SMTC_CMD_PREV: usize = 4;
pub const SMTC_CMD_STOP: usize = 5;

pub struct SmtcController {
    smtc: Option<SystemMediaTransportControls>,
}

impl SmtcController {
    pub fn new(hwnd: HWND) -> Self {
        let smtc = unsafe {
            let _ = RoInitialize(RO_INIT_SINGLETHREADED);
            let class_id = HSTRING::from("Windows.Media.SystemMediaTransportControls");
            let interop: Option<ISystemMediaTransportControlsInterop> =
                RoGetActivationFactory(&class_id).ok();
            let ctrl: Option<SystemMediaTransportControls> = interop.and_then(|i| {
                i.get_for_window(hwnd, &windows::Media::ISystemMediaTransportControls::IID)
                    .map(|raw| SystemMediaTransportControls::from_raw(raw))
            });
            if let Some(ref c) = ctrl {
                let _ = c.SetIsEnabled(true);
                let _ = c.SetIsPlayEnabled(true);
                let _ = c.SetIsPauseEnabled(true);
                let _ = c.SetIsNextEnabled(true);
                let _ = c.SetIsPreviousEnabled(true);
                let _ = c.SetIsStopEnabled(true);
                let _ = c.SetPlaybackStatus(MediaPlaybackStatus::Closed);

                let hwnd_raw = hwnd.0 as isize;
                let handler = TypedEventHandler::<
                    SystemMediaTransportControls,
                    SystemMediaTransportControlsButtonPressedEventArgs,
                >::new(move |_, args| {
                    if let Some(a) = args.as_ref() {
                        if let Ok(btn) = a.Button() {
                            let cmd = match btn {
                                SystemMediaTransportControlsButton::Play => Some(SMTC_CMD_PLAY),
                                SystemMediaTransportControlsButton::Pause => Some(SMTC_CMD_PAUSE),
                                SystemMediaTransportControlsButton::Next => Some(SMTC_CMD_NEXT),
                                SystemMediaTransportControlsButton::Previous => Some(SMTC_CMD_PREV),
                                SystemMediaTransportControlsButton::Stop => Some(SMTC_CMD_STOP),
                                _ => None,
                            };
                            if let Some(code) = cmd {
                                let _ = PostMessageW(
                                    Some(HWND(hwnd_raw as *mut _)),
                                    WM_APP_SMTC,
                                    WPARAM(code),
                                    LPARAM(0),
                                );
                            }
                        }
                    }
                    Ok(())
                });
                let _ = c.ButtonPressed(&handler);
            }
            ctrl
        };
        Self { smtc }
    }

    pub fn set_playback_status(&self, playing: bool, has_track: bool) {
        let Some(ref c) = self.smtc else { return };
        let status = if !has_track {
            MediaPlaybackStatus::Closed
        } else if playing {
            MediaPlaybackStatus::Playing
        } else {
            MediaPlaybackStatus::Paused
        };
        let _ = c.SetPlaybackStatus(status);
    }

    pub fn update_metadata(
        &self,
        title: &str,
        artist: &str,
        album: &str,
        cover_bytes: Option<&[u8]>,
    ) {
        let Some(ref c) = self.smtc else { return };
        let Ok(updater) = c.DisplayUpdater() else { return };
        let _ = updater.ClearAll();
        let _ = updater.SetType(MediaPlaybackType::Music);
        if let Ok(props) = updater.MusicProperties() {
            let _ = props.SetTitle(&HSTRING::from(title));
            let _ = props.SetArtist(&HSTRING::from(artist));
            let _ = props.SetAlbumTitle(&HSTRING::from(album));
        }

        if let Some(bytes) = cover_bytes {
            if let Some(thumb) = make_thumbnail_ref(bytes) {
                let _ = updater.SetThumbnail(&thumb);
            }
        }
        let _ = updater.Update();
    }

    pub fn update_timeline(&self, pos_ms: u64, dur_ms: u64) {
        let Some(ref c) = self.smtc else { return };
        if let Ok(tl) = SystemMediaTransportControlsTimelineProperties::new() {
            let _ = tl.SetStartTime(TimeSpan { Duration: 0 });
            let _ = tl.SetMinSeekTime(TimeSpan { Duration: 0 });
            let _ = tl.SetPosition(TimeSpan {
                Duration: (pos_ms as i64) * 10_000,
            });
            let end_hns = (dur_ms as i64) * 10_000;
            let _ = tl.SetEndTime(TimeSpan { Duration: end_hns });
            let _ = tl.SetMaxSeekTime(TimeSpan { Duration: end_hns });
            let _ = c.UpdateTimelineProperties(&tl);
        }
    }
}

fn make_thumbnail_ref(bytes: &[u8]) -> Option<RandomAccessStreamReference> {
    let stream = InMemoryRandomAccessStream::new().ok()?;
    let out_stream = stream.GetOutputStreamAt(0).ok()?;
    let writer = DataWriter::CreateDataWriter(&out_stream).ok()?;
    writer.WriteBytes(bytes).ok()?;
    writer.StoreAsync().ok()?.get().ok()?;
    writer.FlushAsync().ok()?.get().ok()?;
    let _ = writer.DetachStream();
    let _ = stream.Seek(0);
    RandomAccessStreamReference::CreateFromStream(&stream).ok()
}
