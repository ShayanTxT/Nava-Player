use crate::audio::analyzer::NUM_BARS;
use crate::audio::dsp::{EQ_LABELS, PRESET_KEYS};
use crate::config::{Config, RepeatMode};
use crate::i18n::{fmt_time, Tr};
use crate::library::art_cache::ArtCache;
use crate::library::tags::{LyricsData, Track};
use crate::library::GroupItem;
use crate::theme::{Color, Theme};
use crate::ui::d2d::{
    draw_bitmap_circle, draw_bitmap_rounded, draw_circle, draw_rounded_rect, fill_circle,
    fill_linear_gradient_rounded, fill_radial_circle, fill_rounded_rect, rect_f, AlignH,
    D2dContext, Weight,
};
use crate::ui::icons::{draw_icon, IconKind};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows_numerics::Vector2;

pub const ROW_H: f32 = 60.0;
pub const GRID_CARD_H: f32 = 158.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryTab {
    Tracks,
    Albums,
    Artists,
    Favorites,
    Playlists,
    Queue,
}

impl LibraryTab {
    pub const ALL: &'static [LibraryTab] = &[
        LibraryTab::Tracks,
        LibraryTab::Albums,
        LibraryTab::Artists,
        LibraryTab::Favorites,
        LibraryTab::Playlists,
        LibraryTab::Queue,
    ];

    pub fn label(self, lang: &str) -> &'static str {
        match self {
            LibraryTab::Tracks => Tr::get(lang, "tab_tracks"),
            LibraryTab::Albums => Tr::get(lang, "tab_albums"),
            LibraryTab::Artists => Tr::get(lang, "tab_artists"),
            LibraryTab::Favorites => Tr::get(lang, "tab_favorites"),
            LibraryTab::Playlists => Tr::get(lang, "tab_playlists"),
            LibraryTab::Queue => Tr::get(lang, "tab_queue"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightPanelMode {
    NowPlaying,
    Equalizer,
    Lyrics,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HitTarget {
    None,
    HeaderFolder,
    HeaderRescan,
    HeaderTheme,
    HeaderEq,
    HeaderLyrics,
    HeaderMini,
    HeaderPin,
    HeaderMenu,
    Tab(LibraryTab),
    SearchClear,
    SortButton,
    BackDrill,
    PlayDrillAll,
    NewPlaylist,
    ImportM3u,
    TrackRow(usize),       // visible list row index
    TrackHeart(usize),     // visible list row index
    GroupCard(usize),      // album/artist group index
    PlaylistRow(usize),    // playlist index
    PlaylistPlay(usize),
    PlaylistExport(usize),
    PlaylistDelete(usize),
    ClearQueue,
    EmptyChooseFolder,
    ScrollbarTrack,
    ScrollbarThumb,
    RightMode(RightPanelMode),
    NowHeart,
    NowSpeed,
    NowSleep,
    SeekBar,
    Shuffle,
    Prev,
    PlayPause,
    Next,
    Repeat,
    Mute,
    VolumeBar,
    EqToggle,
    EqReset,
    EqPreset(usize),
    EqPreamp,
    EqBand(usize),
    CrossfadeSlider,
    SpeedChip(usize),
    ReplayGainToggle,
    LyricLine(usize),
    MiniExpand,
}

#[derive(Debug, Clone)]
pub struct HitRect {
    pub rect: D2D_RECT_F,
    pub target: HitTarget,
}

pub struct UiSnapshot<'a> {
    pub w: f32,
    pub h: f32,
    pub theme: Theme,
    pub lang: &'a str,
    pub cfg: &'a Config,
    pub tab: LibraryTab,
    pub right_mode: RightPanelMode,
    pub tracks: &'a [Track],
    pub visible_indices: &'a [usize],
    pub queue_tracks: &'a [Track],
    pub albums: &'a [GroupItem],
    pub artists: &'a [GroupItem],
    pub playlists: &'a [crate::config::Playlist],
    pub drill_title: Option<&'a str>,
    pub active_playlist_idx: Option<usize>,
    pub current_track: Option<&'a Track>,
    pub is_playing: bool,
    pub pos_ms: u64,
    pub dur_ms: u64,
    pub search_rect_out: &'a mut D2D_RECT_F,
    pub has_search_text: bool,
    pub draw_search_placeholder: bool,
    pub scanning: bool,
    pub scan_count: usize,
    pub status_banner: Option<&'a str>,
    pub ram_mb: f64,
    pub scroll_y: f32,
    pub max_scroll_y: &'a mut f32,
    pub list_viewport_out: &'a mut D2D_RECT_F,
    pub seek_rect_out: &'a mut D2D_RECT_F,
    pub volume_rect_out: &'a mut D2D_RECT_F,
    pub eq_preamp_rect_out: &'a mut D2D_RECT_F,
    pub eq_band_rects_out: &'a mut [D2D_RECT_F; 10],
    pub crossfade_rect_out: &'a mut D2D_RECT_F,
    pub spin_angle: f32,
    pub eq_phase: f32,
    pub spectrum: &'a [f32; NUM_BARS],
    pub peaks: &'a [f32; NUM_BARS],
    pub level_rms: f32,
    pub lyrics: Option<&'a LyricsData>,
    pub sleep_remaining_secs: Option<u64>,
    pub sleep_after_track: bool,
    pub hover_target: &'a HitTarget,
    pub seek_hover_frac: Option<f32>,
    pub art_cache: &'a ArtCache,
    pub hits: &'a mut Vec<HitRect>,
}

#[inline]
pub fn pt_in_rect(x: f32, y: f32, r: D2D_RECT_F) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

#[inline]
fn mx(x: f32, bw: f32, cx: f32, cw: f32, rtl: bool) -> f32 {
    if rtl {
        cx + cw - (x - cx + bw)
    } else {
        x
    }
}

#[inline]
fn mrect(x: f32, y: f32, bw: f32, bh: f32, cx: f32, cw: f32, rtl: bool) -> D2D_RECT_F {
    rect_f(mx(x, bw, cx, cw, rtl), y, bw, bh)
}

pub fn render_ui(d2d: &mut D2dContext, rt: &ID2D1RenderTarget, s: &mut UiSnapshot) {
    s.hits.clear();
    let w = s.w.max(300.0);
    let h = s.h.max(140.0);
    let t = s.theme;
    let rtl = s.lang == "fa";

    // Background gradient
    fill_linear_gradient_rounded(
        rt,
        rect_f(0.0, 0.0, w, h),
        0.0,
        t.bg,
        t.bg2,
        Vector2 { X: 0.0, Y: 0.0 },
        Vector2 { X: w * 0.65, Y: h },
    );

    if s.cfg.mini_mode {
        *s.search_rect_out = rect_f(0.0, 0.0, 0.0, 0.0);
        render_mini_player(d2d, rt, s, rtl);
        return;
    }

    let pad = 14.0;
    let gap = 12.0;
    let header_h = 62.0;

    // --------------------------------------------------------- HEADER CARD
    let hdr = rect_f(pad, pad, w - pad * 2.0, header_h);
    fill_rounded_rect(rt, hdr, 16.0, t.panel);
    draw_rounded_rect(rt, hdr, 16.0, t.border, 1.0);

    // Logo vinyl
    let logo_r = mrect(hdr.left + 14.0, hdr.top + 11.0, 40.0, 40.0, hdr.left, hdr.right - hdr.left, rtl);
    let lcx = (logo_r.left + logo_r.right) * 0.5;
    let lcy = (logo_r.top + logo_r.bottom) * 0.5;
    fill_radial_circle(rt, lcx, lcy, 19.0, t.accent, t.accent2);
    draw_circle(rt, lcx, lcy, 15.0, Color::rgba(0, 0, 0, 50), 1.0);
    draw_circle(rt, lcx, lcy, 11.0, Color::rgba(0, 0, 0, 45), 1.0);
    draw_icon(
        &d2d.factory,
        rt,
        rect_f(lcx - 10.0, lcy - 10.0, 20.0, 20.0),
        IconKind::Note,
        t.on_accent,
        1.8,
    );

    // Title + tagline
    let title_x = hdr.left + 64.0;
    let title_box = mrect(title_x, hdr.top + 10.0, 175.0, 24.0, hdr.left, hdr.right - hdr.left, rtl);
    d2d.draw_text(
        rt,
        Tr::get(s.lang, "app_name"),
        title_box,
        18.0,
        Weight::Bold,
        t.text,
        AlignH::Leading,
        true,
        false,
        rtl,
    );
    let tag_box = mrect(title_x, hdr.top + 34.0, 185.0, 18.0, hdr.left, hdr.right - hdr.left, rtl);
    d2d.draw_text(
        rt,
        Tr::get(s.lang, "app_tagline"),
        tag_box,
        11.0,
        Weight::Normal,
        t.dim,
        AlignH::Leading,
        true,
        false,
        rtl,
    );

    // Folder chip button
    let folder_chip_text = if s.cfg.folders.is_empty() {
        Tr::get(s.lang, "choose_folder").to_string()
    } else if s.cfg.folders.len() == 1 {
        let p = std::path::Path::new(&s.cfg.folders[0]);
        p.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&s.cfg.folders[0])
            .to_string()
    } else if rtl {
        format!("{} پوشه", s.cfg.folders.len())
    } else {
        format!("{} folders", s.cfg.folders.len())
    };
    let chip_w = (d2d.measure_text_width(&folder_chip_text, 12.5, Weight::SemiBold, rtl) + 46.0)
        .clamp(108.0, 210.0);
    let chip_r = mrect(hdr.left + 252.0, hdr.top + 13.0, chip_w, 36.0, hdr.left, hdr.right - hdr.left, rtl);
    let chip_hover = *s.hover_target == HitTarget::HeaderFolder;
    fill_linear_gradient_rounded(
        rt,
        chip_r,
        11.0,
        if chip_hover { t.accent } else { t.accent },
        if chip_hover { t.accent } else { t.accent2 },
        Vector2 { X: chip_r.left, Y: chip_r.top },
        Vector2 { X: chip_r.right, Y: chip_r.bottom },
    );
    let folder_ico_r = mrect(chip_r.left + 11.0, chip_r.top + 9.0, 18.0, 18.0, chip_r.left, chip_w, rtl);
    draw_icon(&d2d.factory, rt, folder_ico_r, IconKind::Folder, t.on_accent, 1.8);
    let folder_txt_r = mrect(chip_r.left + 32.0, chip_r.top, chip_w - 40.0, 36.0, chip_r.left, chip_w, rtl);
    d2d.draw_text(
        rt,
        &folder_chip_text,
        folder_txt_r,
        12.5,
        Weight::SemiBold,
        t.on_accent,
        AlignH::Center,
        true,
        false,
        rtl,
    );
    s.hits.push(HitRect {
        rect: chip_r,
        target: HitTarget::HeaderFolder,
    });

    // Header right icon toolbar
    let hdr_btns: [(HitTarget, IconKind, bool); 7] = [
        (HitTarget::HeaderRescan, IconKind::Refresh, s.scanning),
        (HitTarget::HeaderTheme, IconKind::Palette, false),
        (HitTarget::HeaderEq, IconKind::Equalizer, s.right_mode == RightPanelMode::Equalizer),
        (HitTarget::HeaderLyrics, IconKind::Lyrics, s.right_mode == RightPanelMode::Lyrics),
        (HitTarget::HeaderMini, IconKind::MiniPlayer, false),
        (HitTarget::HeaderPin, IconKind::Pin, s.cfg.always_on_top),
        (HitTarget::HeaderMenu, IconKind::Menu, false),
    ];
    let btn_sz = 36.0;
    let btn_gap = 6.0;
    let total_btns_w = hdr_btns.len() as f32 * btn_sz + (hdr_btns.len() - 1) as f32 * btn_gap;
    let start_bx = hdr.right - 14.0 - total_btns_w;
    for (i, (target, icon, active)) in hdr_btns.into_iter().enumerate() {
        let bx = start_bx + i as f32 * (btn_sz + btn_gap);
        let br = mrect(bx, hdr.top + 13.0, btn_sz, btn_sz, hdr.left, hdr.right - hdr.left, rtl);
        let hovered = *s.hover_target == target;
        draw_circle_icon_btn(d2d, rt, br, icon, t, active, hovered, false);
        s.hits.push(HitRect { rect: br, target });
    }

    // --------------------------------------------------------- SPLIT PANELS
    let body_y = hdr.bottom + gap;
    let body_h = (h - pad - body_y).max(200.0);
    let body_w = w - pad * 2.0;
    let right_w = (body_w * 0.38).clamp(340.0, 445.0);
    let left_w = (body_w - gap - right_w).max(320.0);

    let left_panel = mrect(pad, body_y, left_w, body_h, pad, body_w, rtl);
    let right_panel = mrect(pad + left_w + gap, body_y, right_w, body_h, pad, body_w, rtl);

    render_left_library(d2d, rt, s, left_panel, rtl);
    render_right_panel(d2d, rt, s, right_panel, rtl);
}

fn render_left_library(
    d2d: &mut D2dContext,
    rt: &ID2D1RenderTarget,
    s: &mut UiSnapshot,
    panel: D2D_RECT_F,
    rtl: bool,
) {
    let t = s.theme;
    fill_rounded_rect(rt, panel, 16.0, t.panel);
    draw_rounded_rect(rt, panel, 16.0, t.border, 1.0);

    let px = panel.left;
    let pw = panel.right - panel.left;
    let pad = 14.0;
    let inner_x = px + pad;
    let inner_w = pw - pad * 2.0;
    let mut cy = panel.top + pad;

    // 1. Tab Strip
    let tab_h = 32.0;
    let tab_gap = 5.0;
    let tab_count = LibraryTab::ALL.len() as f32;
    let tab_w = ((inner_w - tab_gap * (tab_count - 1.0)) / tab_count).max(50.0);
    for (i, &tab) in LibraryTab::ALL.iter().enumerate() {
        let tx = inner_x + i as f32 * (tab_w + tab_gap);
        let tr = mrect(tx, cy, tab_w, tab_h, px, pw, rtl);
        let active = s.tab == tab;
        let hovered = *s.hover_target == HitTarget::Tab(tab);
        if active {
            fill_rounded_rect(rt, tr, 10.0, t.accent.with_alpha(38));
            draw_rounded_rect(rt, tr, 10.0, t.accent.with_alpha(170), 1.0);
        } else if hovered {
            fill_rounded_rect(rt, tr, 10.0, t.panel2);
        }
        d2d.draw_text(
            rt,
            tab.label(s.lang),
            tr,
            12.0,
            if active { Weight::Bold } else { Weight::SemiBold },
            if active { t.accent } else if hovered { t.text } else { t.dim },
            AlignH::Center,
            true,
            false,
            rtl,
        );
        s.hits.push(HitRect {
            rect: tr,
            target: HitTarget::Tab(tab),
        });
    }
    cy += tab_h + 10.0;

    // 2. Search Bar + Sort Button
    let search_h = 36.0;
    let sort_sz = 36.0;
    let search_box_w = (inner_w - sort_sz - 8.0).max(120.0);
    let search_pill = mrect(inner_x, cy, search_box_w, search_h, px, pw, rtl);
    fill_rounded_rect(rt, search_pill, 11.0, t.panel2);
    draw_rounded_rect(rt, search_pill, 11.0, t.border, 1.0);

    // Search magnifying glass icon
    let s_ico = mrect(search_pill.left + 10.0, cy + 9.0, 18.0, 18.0, search_pill.left, search_box_w, rtl);
    draw_icon(&d2d.factory, rt, s_ico, IconKind::Search, t.dim, 1.7);

    // Clear button inside search pill
    let clear_reserve = if s.has_search_text {
        let cr = mrect(search_pill.right - 30.0, cy + 6.0, 24.0, 24.0, search_pill.left, search_box_w, rtl);
        let hov = *s.hover_target == HitTarget::SearchClear;
        if hov {
            fill_circle(rt, (cr.left + cr.right) * 0.5, (cr.top + cr.bottom) * 0.5, 11.0, t.border);
        }
        draw_icon(&d2d.factory, rt, rect_f(cr.left + 5.0, cr.top + 5.0, 14.0, 14.0), IconKind::Close, t.dim, 1.7);
        s.hits.push(HitRect {
            rect: cr,
            target: HitTarget::SearchClear,
        });
        34.0
    } else {
        10.0
    };

    // Exact area reserved for native Win32 child EDIT control (with WS_CLIPCHILDREN)
    let sr = mrect(
        search_pill.left + 34.0,
        cy + 7.0,
        (search_box_w - 34.0 - clear_reserve).max(40.0),
        search_h - 14.0,
        search_pill.left,
        search_box_w,
        rtl,
    );
    *s.search_rect_out = sr;
    if s.draw_search_placeholder {
        d2d.draw_text(
            rt,
            Tr::get(s.lang, "search_placeholder"),
            sr,
            12.0,
            Weight::Normal,
            t.dim,
            AlignH::Leading,
            true,
            false,
            rtl,
        );
    }

    // Sort button
    let sort_r = mrect(inner_x + search_box_w + 8.0, cy, sort_sz, sort_sz, px, pw, rtl);
    let sort_hov = *s.hover_target == HitTarget::SortButton;
    fill_rounded_rect(rt, sort_r, 11.0, if sort_hov { t.border } else { t.panel2 });
    draw_rounded_rect(rt, sort_r, 11.0, t.border, 1.0);
    draw_icon(
        &d2d.factory,
        rt,
        rect_f(sort_r.left + 8.0, sort_r.top + 8.0, 20.0, 20.0),
        IconKind::Sort,
        if sort_hov { t.text } else { t.dim },
        1.8,
    );
    s.hits.push(HitRect {
        rect: sort_r,
        target: HitTarget::SortButton,
    });
    cy += search_h + 10.0;

    // 3. Optional Sub-bar (Drill-down / Playlist actions / Queue clear)
    if let Some(dtitle) = s.drill_title {
        let sub_h = 34.0;
        let sub_r = rect_f(inner_x, cy, inner_w, sub_h);
        fill_rounded_rect(rt, sub_r, 10.0, t.panel2);
        let back_r = mrect(inner_x + 6.0, cy + 4.0, 74.0, 26.0, px, pw, rtl);
        let bhov = *s.hover_target == HitTarget::BackDrill;
        fill_rounded_rect(rt, back_r, 8.0, if bhov { t.border } else { t.panel });
        d2d.draw_text(
            rt,
            Tr::get(s.lang, "back"),
            back_r,
            11.5,
            Weight::SemiBold,
            t.text,
            AlignH::Center,
            true,
            false,
            rtl,
        );
        s.hits.push(HitRect {
            rect: back_r,
            target: HitTarget::BackDrill,
        });

        let play_r = mrect(inner_x + inner_w - 92.0, cy + 4.0, 86.0, 26.0, px, pw, rtl);
        fill_rounded_rect(rt, play_r, 8.0, t.accent);
        d2d.draw_text(
            rt,
            Tr::get(s.lang, "play_now"),
            play_r,
            11.5,
            Weight::Bold,
            t.on_accent,
            AlignH::Center,
            true,
            false,
            rtl,
        );
        s.hits.push(HitRect {
            rect: play_r,
            target: HitTarget::PlayDrillAll,
        });

        let title_r = mrect(inner_x + 88.0, cy, inner_w - 188.0, sub_h, px, pw, rtl);
        d2d.draw_text(rt, dtitle, title_r, 12.5, Weight::Bold, t.accent, AlignH::Center, true, false, rtl);
        cy += sub_h + 8.0;
    } else if s.tab == LibraryTab::Playlists {
        let sub_h = 32.0;
        let new_r = mrect(inner_x, cy, 152.0, sub_h, px, pw, rtl);
        fill_rounded_rect(rt, new_r, 9.0, t.accent);
        d2d.draw_text(
            rt,
            Tr::get(s.lang, "new_playlist"),
            new_r,
            12.0,
            Weight::Bold,
            t.on_accent,
            AlignH::Center,
            true,
            false,
            rtl,
        );
        s.hits.push(HitRect {
            rect: new_r,
            target: HitTarget::NewPlaylist,
        });

        let imp_r = mrect(inner_x + 160.0, cy, 146.0, sub_h, px, pw, rtl);
        fill_rounded_rect(rt, imp_r, 9.0, t.panel2);
        draw_rounded_rect(rt, imp_r, 9.0, t.border, 1.0);
        d2d.draw_text(
            rt,
            Tr::get(s.lang, "import_m3u"),
            imp_r,
            11.5,
            Weight::SemiBold,
            t.text,
            AlignH::Center,
            true,
            false,
            rtl,
        );
        s.hits.push(HitRect {
            rect: imp_r,
            target: HitTarget::ImportM3u,
        });
        cy += sub_h + 8.0;
    } else if s.tab == LibraryTab::Queue && !s.queue_tracks.is_empty() {
        let sub_h = 28.0;
        let clr_r = mrect(inner_x + inner_w - 120.0, cy, 120.0, sub_h, px, pw, rtl);
        fill_rounded_rect(rt, clr_r, 8.0, t.panel2);
        draw_rounded_rect(rt, clr_r, 8.0, t.border, 1.0);
        d2d.draw_text(
            rt,
            Tr::get(s.lang, "clear_queue"),
            clr_r,
            11.5,
            Weight::SemiBold,
            t.dim,
            AlignH::Center,
            true,
            false,
            rtl,
        );
        s.hits.push(HitRect {
            rect: clr_r,
            target: HitTarget::ClearQueue,
        });
        cy += sub_h + 6.0;
    }

    // 4. Footer status bar
    let footer_h = 22.0;
    let footer_y = panel.bottom - 10.0 - footer_h;
    let list_h = (footer_y - 6.0 - cy).max(60.0);
    let sb_w = 8.0;
    let list_area = mrect(inner_x, cy, inner_w - sb_w - 4.0, list_h, px, pw, rtl);
    let sb_rect = mrect(inner_x + inner_w - sb_w, cy, sb_w, list_h, px, pw, rtl);
    *s.list_viewport_out = list_area;

    // 5. Render scrollable content inside list_area (with Direct2D axis-aligned clip!)
    unsafe {
        rt.PushAxisAlignedClip(&list_area, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    }

    let content_h = match s.tab {
        LibraryTab::Albums if s.drill_title.is_none() => {
            render_group_grid(d2d, rt, s, list_area, s.albums, rtl)
        }
        LibraryTab::Artists if s.drill_title.is_none() => {
            render_group_grid(d2d, rt, s, list_area, s.artists, rtl)
        }
        LibraryTab::Playlists if s.active_playlist_idx.is_none() => {
            render_playlists_list(d2d, rt, s, list_area, rtl)
        }
        LibraryTab::Queue => render_queue_list(d2d, rt, s, list_area, rtl),
        _ => render_track_rows(d2d, rt, s, list_area, rtl),
    };

    unsafe {
        rt.PopAxisAlignedClip();
    }

    *s.max_scroll_y = (content_h - list_h).max(0.0);
    if *s.max_scroll_y > 1.0 {
        fill_rounded_rect(rt, sb_rect, 4.0, t.panel2.with_alpha(120));
        let ratio = (list_h / content_h).clamp(0.08, 1.0);
        let thumb_h = (list_h * ratio).max(28.0);
        let scroll_frac = (s.scroll_y / *s.max_scroll_y).clamp(0.0, 1.0);
        let thumb_y = sb_rect.top + (list_h - thumb_h) * scroll_frac;
        let thumb_r = rect_f(sb_rect.left, thumb_y, sb_w, thumb_h);
        let hov = *s.hover_target == HitTarget::ScrollbarThumb;
        fill_rounded_rect(rt, thumb_r, 4.0, if hov { t.accent } else { t.border });
        s.hits.push(HitRect {
            rect: thumb_r,
            target: HitTarget::ScrollbarThumb,
        });
        s.hits.push(HitRect {
            rect: sb_rect,
            target: HitTarget::ScrollbarTrack,
        });
    }

    // 6. Footer status + live memory badge
    let total_secs: u64 = s.tracks.iter().map(|tr| tr.duration_ms / 1000).sum();
    let status_text = if let Some(msg) = s.status_banner {
        msg.to_string()
    } else if s.scanning {
        format!("{} {}", Tr::get(s.lang, "scanning"), s.scan_count)
    } else if s.tracks.is_empty() {
        String::new()
    } else {
        let filtered = if s.visible_indices.len() != s.tracks.len() {
            Some(s.visible_indices.len())
        } else {
            None
        };
        Tr::tracks_summary(s.lang, s.tracks.len(), total_secs, filtered)
    };

    let mem_text = if s.ram_mb > 0.1 {
        format!("{:.1} MB", s.ram_mb)
    } else {
        String::new()
    };
    let mem_w = 72.0;
    let status_r = mrect(inner_x, footer_y, inner_w - mem_w - 8.0, footer_h, px, pw, rtl);
    d2d.draw_text(rt, &status_text, status_r, 11.0, Weight::Normal, t.dim, AlignH::Leading, true, false, rtl);
    if !mem_text.is_empty() {
        let mem_r = mrect(inner_x + inner_w - mem_w, footer_y + 1.0, mem_w, footer_h - 2.0, px, pw, rtl);
        fill_rounded_rect(rt, mem_r, 6.0, t.panel2);
        d2d.draw_text(rt, &mem_text, mem_r, 10.5, Weight::SemiBold, t.accent, AlignH::Center, true, false, false);
    }
}

fn render_track_rows(
    d2d: &mut D2dContext,
    rt: &ID2D1RenderTarget,
    s: &mut UiSnapshot,
    area: D2D_RECT_F,
    rtl: bool,
) -> f32 {
    let t = s.theme;
    if s.tracks.is_empty() {
        render_empty_state(d2d, rt, s, area, rtl);
        return area.bottom - area.top;
    }
    if s.visible_indices.is_empty() {
        let msg = if s.tab == LibraryTab::Favorites {
            Tr::get(s.lang, "no_favorites")
        } else if rtl {
            "نتیجه‌ای پیدا نشد"
        } else {
            "No matching tracks"
        };
        d2d.draw_text(rt, msg, area, 13.0, Weight::Normal, t.dim, AlignH::Center, true, true, rtl);
        return area.bottom - area.top;
    }

    let count = s.visible_indices.len();
    let total_h = count as f32 * ROW_H;
    let view_h = area.bottom - area.top;
    let first_vis = ((s.scroll_y / ROW_H).floor() as isize).max(0) as usize;
    let last_vis = (((s.scroll_y + view_h) / ROW_H).ceil() as usize + 1).min(count);

    let cur_key = s.current_track.map(|tr| tr.key.as_str()).unwrap_or("");
    let aw = area.right - area.left;

    for vis_i in first_vis..last_vis {
        let lib_idx = s.visible_indices[vis_i];
        let track = &s.tracks[lib_idx];
        let row_y = area.top + vis_i as f32 * ROW_H - s.scroll_y;
        let row = rect_f(area.left + 2.0, row_y + 2.0, aw - 4.0, ROW_H - 4.0);
        let rx = row.left;
        let rw = row.right - row.left;

        let playing = !cur_key.is_empty() && track.key == cur_key;
        let hovered = *s.hover_target == HitTarget::TrackRow(vis_i)
            || *s.hover_target == HitTarget::TrackHeart(vis_i);

        if playing {
            fill_rounded_rect(rt, row, 12.0, t.accent.with_alpha(32));
            draw_rounded_rect(rt, row, 12.0, t.accent, 1.1);
        } else if hovered {
            fill_rounded_rect(rt, row, 12.0, t.text.with_alpha(12));
        }

        // Album thumbnail
        let art_sz = 42.0;
        let art_r = mrect(rx + 8.0, row.top + (row.bottom - row.top - art_sz) * 0.5, art_sz, art_sz, rx, rw, rtl);
        if let Some(img) = s.art_cache.get_thumb(&track.path) {
            if let Some(bmp) = d2d.get_or_upload_thumb(rt, &track.path, &img) {
                draw_bitmap_rounded(&d2d.factory, rt, &bmp, art_r, 9.0);
            }
        } else {
            fill_rounded_rect(rt, art_r, 9.0, t.accent.with_alpha(30));
            draw_icon(
                &d2d.factory,
                rt,
                rect_f(art_r.left + 10.0, art_r.top + 10.0, 22.0, 22.0),
                IconKind::Note,
                t.accent,
                1.7,
            );
        }

        // Right-side heart + duration + equalizer
        let fav = s.cfg.favorites.contains(&track.key);
        let heart_r = mrect(rx + rw - 92.0, row.top + 14.0, 28.0, 28.0, rx, rw, rtl);
        let h_hov = *s.hover_target == HitTarget::TrackHeart(vis_i);
        if fav || hovered || h_hov {
            draw_icon(
                &d2d.factory,
                rt,
                rect_f(heart_r.left + 6.0, heart_r.top + 6.0, 16.0, 16.0),
                if fav { IconKind::HeartFilled } else { IconKind::Heart },
                if fav || h_hov { t.accent } else { t.dim },
                1.6,
            );
        }
        s.hits.push(HitRect {
            rect: heart_r,
            target: HitTarget::TrackHeart(vis_i),
        });

        let dur_w = if playing { 38.0 } else { 52.0 };
        let dur_x = if playing { rx + rw - 62.0 } else { rx + rw - 60.0 };
        let dur_r = mrect(dur_x, row.top, dur_w, row.bottom - row.top, rx, rw, rtl);
        d2d.draw_text(
            rt,
            &track.format_duration(),
            dur_r,
            11.5,
            Weight::Normal,
            t.dim,
            AlignH::Trailing,
            true,
            false,
            false,
        );

        if playing {
            let eq_x = mx(rx + rw - 22.0, 16.0, rx, rw, rtl);
            let eq_base = row.bottom - 19.0;
            for b in 0..4 {
                let amp = if s.is_playing {
                    0.25 + 0.75 * (s.eq_phase * 0.9 + b as f32 * 0.85).sin().abs()
                } else {
                    0.32
                };
                let bh = 4.0 + 11.0 * amp;
                fill_rounded_rect(
                    rt,
                    rect_f(eq_x + b as f32 * 4.2, eq_base - bh, 2.6, bh),
                    1.3,
                    t.accent,
                );
            }
        }

        // Title & Subtitle
        let text_left = rx + 58.0;
        let text_w = (rw - 58.0 - 98.0).max(50.0);
        let title_r = mrect(text_left, row.top + 7.0, text_w, 22.0, rx, rw, rtl);
        d2d.draw_text(
            rt,
            track.display_title(),
            title_r,
            13.2,
            Weight::Bold,
            if playing { t.accent } else { t.text },
            AlignH::Leading,
            true,
            false,
            rtl,
        );

        let artist = track.display_artist(Tr::get(s.lang, "unknown_artist"));
        let sub = if track.album.is_empty() {
            artist.to_string()
        } else {
            format!("{}  ·  {}", artist, track.album)
        };
        let sub_r = mrect(text_left, row.top + 29.0, text_w, 18.0, rx, rw, rtl);
        d2d.draw_text(rt, &sub, sub_r, 11.3, Weight::Normal, t.dim, AlignH::Leading, true, false, rtl);

        s.hits.push(HitRect {
            rect: row,
            target: HitTarget::TrackRow(vis_i),
        });
    }

    total_h
}

fn render_group_grid(
    d2d: &mut D2dContext,
    rt: &ID2D1RenderTarget,
    s: &mut UiSnapshot,
    area: D2D_RECT_F,
    groups: &[GroupItem],
    rtl: bool,
) -> f32 {
    let t = s.theme;
    if groups.is_empty() {
        render_empty_state(d2d, rt, s, area, rtl);
        return area.bottom - area.top;
    }

    let aw = area.right - area.left;
    let cols = if aw >= 540.0 { 3 } else { 2 };
    let gap = 10.0;
    let card_w = (aw - gap * (cols as f32 - 1.0)) / cols as f32;
    let rows = (groups.len() + cols - 1) / cols;
    let total_h = rows as f32 * (GRID_CARD_H + gap);

    for (idx, g) in groups.iter().enumerate() {
        let r_idx = idx / cols;
        let c_idx = idx % cols;
        let cy = area.top + r_idx as f32 * (GRID_CARD_H + gap) - s.scroll_y;
        if cy + GRID_CARD_H < area.top || cy > area.bottom {
            continue;
        }
        let cx_raw = area.left + c_idx as f32 * (card_w + gap);
        let card = mrect(cx_raw, cy, card_w, GRID_CARD_H, area.left, aw, rtl);
        let hov = *s.hover_target == HitTarget::GroupCard(idx);
        fill_rounded_rect(rt, card, 13.0, if hov { t.border.with_alpha(180) } else { t.panel2 });
        draw_rounded_rect(rt, card, 13.0, if hov { t.accent } else { t.border }, 1.0);

        let art_sz = 92.0;
        let art_r = rect_f(card.left + (card_w - art_sz) * 0.5, card.top + 10.0, art_sz, art_sz);
        if let Some(img) = s.art_cache.get_thumb(&g.sample_track_path) {
            if let Some(bmp) = d2d.get_or_upload_thumb(rt, &g.sample_track_path, &img) {
                draw_bitmap_rounded(&d2d.factory, rt, &bmp, art_r, 12.0);
            }
        } else {
            fill_rounded_rect(rt, art_r, 12.0, t.accent.with_alpha(30));
            draw_icon(
                &d2d.factory,
                rt,
                rect_f(art_r.left + 26.0, art_r.top + 26.0, 40.0, 40.0),
                IconKind::Note,
                t.accent,
                1.8,
            );
        }

        d2d.draw_text(
            rt,
            &g.name,
            rect_f(card.left + 8.0, card.top + 108.0, card_w - 16.0, 20.0),
            12.2,
            Weight::Bold,
            t.text,
            AlignH::Center,
            true,
            false,
            rtl,
        );

        let meta = if g.subtitle.is_empty() {
            if rtl {
                format!("{} آهنگ", g.track_indices.len())
            } else {
                format!("{} tracks", g.track_indices.len())
            }
        } else {
            format!("{} · {}", g.subtitle, g.track_indices.len())
        };
        d2d.draw_text(
            rt,
            &meta,
            rect_f(card.left + 8.0, card.top + 130.0, card_w - 16.0, 18.0),
            10.8,
            Weight::Normal,
            t.dim,
            AlignH::Center,
            true,
            false,
            rtl,
        );

        s.hits.push(HitRect {
            rect: card,
            target: HitTarget::GroupCard(idx),
        });
    }

    total_h
}

fn render_playlists_list(
    d2d: &mut D2dContext,
    rt: &ID2D1RenderTarget,
    s: &mut UiSnapshot,
    area: D2D_RECT_F,
    rtl: bool,
) -> f32 {
    let t = s.theme;
    if s.playlists.is_empty() {
        d2d.draw_text(
            rt,
            Tr::get(s.lang, "no_playlists"),
            area,
            13.0,
            Weight::Normal,
            t.dim,
            AlignH::Center,
            true,
            true,
            rtl,
        );
        return area.bottom - area.top;
    }

    let aw = area.right - area.left;
    let total_h = s.playlists.len() as f32 * ROW_H;

    for (idx, pl) in s.playlists.iter().enumerate() {
        let ry = area.top + idx as f32 * ROW_H - s.scroll_y;
        if ry + ROW_H < area.top || ry > area.bottom {
            continue;
        }
        let row = rect_f(area.left + 2.0, ry + 3.0, aw - 4.0, ROW_H - 6.0);
        let rx = row.left;
        let rw = row.right - row.left;
        let hov = *s.hover_target == HitTarget::PlaylistRow(idx);
        fill_rounded_rect(rt, row, 12.0, if hov { t.border.with_alpha(150) } else { t.panel2 });
        draw_rounded_rect(rt, row, 12.0, t.border, 1.0);

        let name_r = mrect(rx + 14.0, row.top + 8.0, (rw - 230.0).max(80.0), 22.0, rx, rw, rtl);
        d2d.draw_text(rt, &pl.name, name_r, 13.5, Weight::Bold, t.text, AlignH::Leading, true, false, rtl);
        let cnt_txt = if rtl {
            format!("{} آهنگ", pl.track_keys.len())
        } else {
            format!("{} tracks", pl.track_keys.len())
        };
        let cnt_r = mrect(rx + 14.0, row.top + 30.0, 140.0, 18.0, rx, rw, rtl);
        d2d.draw_text(rt, &cnt_txt, cnt_r, 11.2, Weight::Normal, t.dim, AlignH::Leading, true, false, rtl);

        let play_r = mrect(rx + rw - 208.0, row.top + 12.0, 62.0, 30.0, rx, rw, rtl);
        fill_rounded_rect(rt, play_r, 8.0, t.accent);
        d2d.draw_text(rt, Tr::get(s.lang, "play"), play_r, 11.5, Weight::Bold, t.on_accent, AlignH::Center, true, false, rtl);
        s.hits.push(HitRect { rect: play_r, target: HitTarget::PlaylistPlay(idx) });

        let exp_r = mrect(rx + rw - 138.0, row.top + 12.0, 66.0, 30.0, rx, rw, rtl);
        fill_rounded_rect(rt, exp_r, 8.0, t.panel);
        d2d.draw_text(rt, "M3U", exp_r, 11.0, Weight::SemiBold, t.text, AlignH::Center, true, false, false);
        s.hits.push(HitRect { rect: exp_r, target: HitTarget::PlaylistExport(idx) });

        let del_r = mrect(rx + rw - 64.0, row.top + 12.0, 52.0, 30.0, rx, rw, rtl);
        fill_rounded_rect(rt, del_r, 8.0, t.danger.with_alpha(45));
        draw_icon(
            &d2d.factory,
            rt,
            rect_f(del_r.left + 18.0, del_r.top + 7.0, 16.0, 16.0),
            IconKind::Close,
            t.danger,
            1.7,
        );
        s.hits.push(HitRect { rect: del_r, target: HitTarget::PlaylistDelete(idx) });

        s.hits.push(HitRect {
            rect: row,
            target: HitTarget::PlaylistRow(idx),
        });
    }

    total_h
}

fn render_queue_list(
    d2d: &mut D2dContext,
    rt: &ID2D1RenderTarget,
    s: &mut UiSnapshot,
    area: D2D_RECT_F,
    rtl: bool,
) -> f32 {
    let t = s.theme;
    if s.queue_tracks.is_empty() {
        let msg = if rtl {
            "صف پخش خالی است — روی هر آهنگ راست‌کلیک کن تا اضافه شود"
        } else {
            "Up Next queue is empty — right-click any track to enqueue"
        };
        d2d.draw_text(rt, msg, area, 13.0, Weight::Normal, t.dim, AlignH::Center, true, true, rtl);
        return area.bottom - area.top;
    }

    let aw = area.right - area.left;
    let total_h = s.queue_tracks.len() as f32 * ROW_H;
    for (idx, tr) in s.queue_tracks.iter().enumerate() {
        let ry = area.top + idx as f32 * ROW_H - s.scroll_y;
        if ry + ROW_H < area.top || ry > area.bottom {
            continue;
        }
        let row = rect_f(area.left + 2.0, ry + 2.0, aw - 4.0, ROW_H - 4.0);
        let rx = row.left;
        let rw = row.right - row.left;
        fill_rounded_rect(rt, row, 11.0, t.panel2);

        let num_r = mrect(rx + 10.0, row.top, 28.0, row.bottom - row.top, rx, rw, rtl);
        d2d.draw_text(rt, &format!("{}", idx + 1), num_r, 12.0, Weight::Bold, t.accent, AlignH::Center, true, false, false);

        let title_r = mrect(rx + 42.0, row.top + 8.0, rw - 110.0, 22.0, rx, rw, rtl);
        d2d.draw_text(rt, tr.display_title(), title_r, 13.0, Weight::Bold, t.text, AlignH::Leading, true, false, rtl);
        let sub_r = mrect(rx + 42.0, row.top + 29.0, rw - 110.0, 18.0, rx, rw, rtl);
        d2d.draw_text(
            rt,
            tr.display_artist(Tr::get(s.lang, "unknown_artist")),
            sub_r,
            11.2,
            Weight::Normal,
            t.dim,
            AlignH::Leading,
            true,
            false,
            rtl,
        );
        let dur_r = mrect(rx + rw - 60.0, row.top, 50.0, row.bottom - row.top, rx, rw, rtl);
        d2d.draw_text(rt, &tr.format_duration(), dur_r, 11.5, Weight::Normal, t.dim, AlignH::Trailing, true, false, false);
    }
    total_h
}

fn render_empty_state(
    d2d: &mut D2dContext,
    rt: &ID2D1RenderTarget,
    s: &mut UiSnapshot,
    area: D2D_RECT_F,
    rtl: bool,
) {
    let t = s.theme;
    let cx = (area.left + area.right) * 0.5;
    let cy = (area.top + area.bottom) * 0.5 - 16.0;
    draw_icon(
        &d2d.factory,
        rt,
        rect_f(cx - 32.0, cy - 86.0, 64.0, 64.0),
        IconKind::Folder,
        t.accent.with_alpha(190),
        1.6,
    );
    d2d.draw_text(
        rt,
        Tr::get(s.lang, "empty_library"),
        rect_f(area.left + 24.0, cy - 12.0, area.right - area.left - 48.0, 28.0),
        16.0,
        Weight::Bold,
        t.text,
        AlignH::Center,
        true,
        false,
        rtl,
    );
    d2d.draw_text(
        rt,
        Tr::get(s.lang, "empty_library_hint"),
        rect_f(area.left + 32.0, cy + 18.0, area.right - area.left - 64.0, 42.0),
        12.5,
        Weight::Normal,
        t.dim,
        AlignH::Center,
        true,
        true,
        rtl,
    );
    let btn_r = rect_f(cx - 95.0, cy + 72.0, 190.0, 40.0);
    fill_linear_gradient_rounded(
        rt,
        btn_r,
        12.0,
        t.accent,
        t.accent2,
        Vector2 { X: btn_r.left, Y: btn_r.top },
        Vector2 { X: btn_r.right, Y: btn_r.bottom },
    );
    d2d.draw_text(
        rt,
        Tr::get(s.lang, "choose_folder"),
        btn_r,
        13.0,
        Weight::Bold,
        t.on_accent,
        AlignH::Center,
        true,
        false,
        rtl,
    );
    s.hits.push(HitRect {
        rect: btn_r,
        target: HitTarget::EmptyChooseFolder,
    });
}

fn render_right_panel(
    d2d: &mut D2dContext,
    rt: &ID2D1RenderTarget,
    s: &mut UiSnapshot,
    panel: D2D_RECT_F,
    rtl: bool,
) {
    let t = s.theme;
    fill_rounded_rect(rt, panel, 16.0, t.panel);
    draw_rounded_rect(rt, panel, 16.0, t.border, 1.0);

    let px = panel.left;
    let pw = panel.right - panel.left;
    let pad = 18.0;
    let inner_x = px + pad;
    let inner_w = pw - pad * 2.0;

    // Top 3-way pill switch: Now Playing | EQ | Lyrics
    let modes = [
        (RightPanelMode::NowPlaying, Tr::get(s.lang, "now_playing")),
        (RightPanelMode::Equalizer, if rtl { "اکولایزر" } else { "Equalizer" }),
        (RightPanelMode::Lyrics, if rtl { "متن آهنگ" } else { "Lyrics" }),
    ];
    let sw_w = (inner_w - 10.0) / 3.0;
    let sw_y = panel.top + 14.0;
    for (i, (m, label)) in modes.into_iter().enumerate() {
        let r = mrect(inner_x + i as f32 * (sw_w + 5.0), sw_y, sw_w, 28.0, px, pw, rtl);
        let active = s.right_mode == m;
        let hov = *s.hover_target == HitTarget::RightMode(m);
        if active {
            fill_rounded_rect(rt, r, 9.0, t.accent.with_alpha(38));
            draw_rounded_rect(rt, r, 9.0, t.accent.with_alpha(160), 1.0);
        } else if hov {
            fill_rounded_rect(rt, r, 9.0, t.panel2);
        }
        d2d.draw_text(
            rt,
            label,
            r,
            11.2,
            if active { Weight::Bold } else { Weight::SemiBold },
            if active { t.accent } else { t.dim },
            AlignH::Center,
            true,
            false,
            rtl,
        );
        s.hits.push(HitRect {
            rect: r,
            target: HitTarget::RightMode(m),
        });
    }

    let content_area = rect_f(inner_x, sw_y + 38.0, inner_w, panel.bottom - pad - (sw_y + 38.0));
    match s.right_mode {
        RightPanelMode::NowPlaying => render_now_playing(d2d, rt, s, content_area, rtl),
        RightPanelMode::Equalizer => render_equalizer(d2d, rt, s, content_area, rtl),
        RightPanelMode::Lyrics => render_lyrics(d2d, rt, s, content_area, rtl),
    }
}

fn render_now_playing(
    d2d: &mut D2dContext,
    rt: &ID2D1RenderTarget,
    s: &mut UiSnapshot,
    area: D2D_RECT_F,
    rtl: bool,
) {
    let t = s.theme;
    let cx = (area.left + area.right) * 0.5;
    let aw = area.right - area.left;
    let ah = area.bottom - area.top;

    // Cover Art / Vinyl size responsive to vertical room
    let vis_h = if s.cfg.visualizer_enabled && s.current_track.is_some() && ah > 440.0 {
        38.0
    } else {
        0.0
    };
    let cover_d = ((ah - vis_h - 280.0).max(128.0)).min(aw * 0.64).min(230.0);
    let cover_r = cover_d * 0.5;
    let cover_cy = area.top + cover_r + 8.0;

    // Ambient pulse glow synced gently to RMS level
    let glow_alpha = (32.0 + s.level_rms * 70.0).min(110.0) as u8;
    fill_circle(rt, cx, cover_cy, cover_r + 8.0 + s.level_rms * 8.0, t.accent.with_alpha(glow_alpha / 3));
    fill_circle(rt, cx + 2.0, cover_cy + 5.0, cover_r, Color::rgba(0, 0, 0, 100));

    let hero_bmp = s
        .current_track
        .and_then(|tr| s.art_cache.get_hero(&tr.path).map(|img| (tr.path.clone(), img)))
        .and_then(|(path, img)| d2d.get_or_upload_hero(rt, &path, &img));

    if let Some(bmp) = hero_bmp {
        draw_bitmap_circle(&d2d.factory, rt, &bmp, cx, cover_cy, cover_r);
        draw_circle(rt, cx, cover_cy, cover_r, t.border, 2.0);
    } else {
        // Spinning vinyl fallback
        fill_radial_circle(rt, cx, cover_cy, cover_r, t.panel2, t.bg);
        for g in 0..6 {
            let rr = cover_r * (0.40 + 0.095 * g as f32);
            draw_circle(rt, cx, cover_cy, rr, Color::rgba(255, 255, 255, 18), 1.0);
        }
        // Subtle rotating shine spoke
        let rad = s.spin_angle.to_radians();
        unsafe {
            if let Ok(b) = rt.CreateSolidColorBrush(&t.accent.with_alpha(48).d2d(), None) {
                let p1 = Vector2 {
                    X: cx + rad.cos() * cover_r * 0.32,
                    Y: cover_cy + rad.sin() * cover_r * 0.32,
                };
                let p2 = Vector2 {
                    X: cx + rad.cos() * cover_r * 0.90,
                    Y: cover_cy + rad.sin() * cover_r * 0.90,
                };
                rt.DrawLine(p1, p2, &b, 3.0, None);
            }
        }
        fill_circle(rt, cx, cover_cy, cover_r * 0.22, t.accent);
        fill_circle(rt, cx, cover_cy, cover_r * 0.07, t.panel);
        draw_circle(rt, cx, cover_cy, cover_r, t.border, 2.0);
    }

    let mut cy = cover_cy + cover_r + 14.0;

    // Real-time 36-bar FFT Spectrum Visualizer
    if vis_h > 0.0 {
        let vw = (aw - 24.0).min(300.0);
        let vx = cx - vw * 0.5;
        let bar_gap = 2.5;
        let bw = ((vw - bar_gap * (NUM_BARS as f32 - 1.0)) / NUM_BARS as f32).max(2.0);
        let base_y = cy + vis_h;
        for i in 0..NUM_BARS {
            let amp = s.spectrum[i].clamp(0.03, 1.0);
            let bh = (vis_h * amp).max(3.0);
            let bx = vx + i as f32 * (bw + bar_gap);
            let col = if amp > 0.65 { t.accent } else { t.accent2.with_alpha(200) };
            fill_rounded_rect(rt, rect_f(bx, base_y - bh, bw, bh), bw * 0.4, col);
            let pk = s.peaks[i].clamp(0.0, 1.0);
            if pk > 0.12 {
                let py = base_y - (vis_h * pk).min(vis_h);
                fill_rounded_rect(rt, rect_f(bx, py - 2.0, bw, 2.0), 1.0, t.text.with_alpha(150));
            }
        }
        cy += vis_h + 12.0;
    }

    // Track Metadata
    let title_str = s
        .current_track
        .map(|tr| tr.display_title())
        .unwrap_or_else(|| Tr::get(s.lang, "nothing_playing"));
    let artist_str = s
        .current_track
        .map(|tr| tr.display_artist(Tr::get(s.lang, "unknown_artist")))
        .unwrap_or_else(|| Tr::get(s.lang, "pick_a_song"));
    let detail_str = if let Some(tr) = s.current_track {
        let mut parts = Vec::new();
        if !tr.album.is_empty() {
            parts.push(tr.album.clone());
        }
        if !tr.ext.is_empty() {
            parts.push(tr.ext.clone());
        }
        if tr.bitrate_kbps > 0 {
            parts.push(format!("{} kbps", tr.bitrate_kbps));
        }
        if tr.sample_rate > 0 {
            parts.push(format!("{:.1} kHz", tr.sample_rate as f32 / 1000.0));
        }
        parts.join(" · ")
    } else {
        String::new()
    };

    d2d.draw_text(rt, title_str, rect_f(area.left, cy, aw, 46.0), 18.5, Weight::Bold, t.text, AlignH::Center, false, true, rtl);
    cy += 44.0;
    d2d.draw_text(rt, artist_str, rect_f(area.left, cy, aw, 22.0), 13.5, Weight::SemiBold, t.accent, AlignH::Center, true, false, rtl);
    cy += 22.0;
    if !detail_str.is_empty() {
        d2d.draw_text(rt, &detail_str, rect_f(area.left, cy, aw, 18.0), 11.0, Weight::Normal, t.dim, AlignH::Center, true, false, false);
    }
    cy += 24.0;

    // Quick Action Pills (Heart | Speed | Sleep Timer)
    let is_fav = s
        .current_track
        .map(|tr| s.cfg.favorites.contains(&tr.key))
        .unwrap_or(false);
    let pill_y = cy;
    let speed_lbl = format!("{:.2}x", s.cfg.playback_speed).trim_end_matches('0').trim_end_matches('.').to_string() + if (s.cfg.playback_speed - 1.0).abs() < 0.01 || (s.cfg.playback_speed - 2.0).abs() < 0.01 { "" } else { "" };
    let speed_str = if (s.cfg.playback_speed - 1.0).abs() < 0.01 {
        "1.0x".to_string()
    } else {
        format!("{:.2}x", s.cfg.playback_speed)
    };
    let sleep_str = if s.sleep_after_track {
        if rtl { "بعد از آهنگ".to_string() } else { "1 track".to_string() }
    } else if let Some(rem) = s.sleep_remaining_secs {
        fmt_time(rem as f64)
    } else if rtl {
        "تایمر".to_string()
    } else {
        "Sleep".to_string()
    };

    let p_heart = rect_f(cx - 104.0, pill_y, 34.0, 26.0);
    let p_speed = rect_f(cx - 62.0, pill_y, 58.0, 26.0);
    let p_sleep = rect_f(cx + 4.0, pill_y, 98.0, 26.0);

    fill_rounded_rect(rt, p_heart, 13.0, if is_fav { t.accent.with_alpha(40) } else { t.panel2 });
    draw_icon(&d2d.factory, rt, rect_f(p_heart.left + 9.0, p_heart.top + 5.0, 16.0, 16.0), if is_fav { IconKind::HeartFilled } else { IconKind::Heart }, if is_fav { t.accent } else { t.dim }, 1.6);
    s.hits.push(HitRect { rect: p_heart, target: HitTarget::NowHeart });

    let sp_active = (s.cfg.playback_speed - 1.0).abs() > 0.02;
    fill_rounded_rect(rt, p_speed, 13.0, if sp_active { t.accent.with_alpha(40) } else { t.panel2 });
    d2d.draw_text(rt, &speed_str, p_speed, 11.0, Weight::SemiBold, if sp_active { t.accent } else { t.dim }, AlignH::Center, true, false, false);
    s.hits.push(HitRect { rect: p_speed, target: HitTarget::NowSpeed });

    let sl_active = s.sleep_after_track || s.sleep_remaining_secs.is_some();
    fill_rounded_rect(rt, p_sleep, 13.0, if sl_active { t.accent.with_alpha(40) } else { t.panel2 });
    draw_icon(&d2d.factory, rt, rect_f(p_sleep.left + 8.0, p_sleep.top + 5.0, 15.0, 15.0), IconKind::Clock, if sl_active { t.accent } else { t.dim }, 1.6);
    d2d.draw_text(rt, &sleep_str, rect_f(p_sleep.left + 24.0, p_sleep.top, 68.0, 26.0), 11.0, Weight::SemiBold, if sl_active { t.accent } else { t.dim }, AlignH::Center, true, false, rtl);
    s.hits.push(HitRect { rect: p_sleep, target: HitTarget::NowSleep });

    // Anchor bottom controls cleanly
    let hint_y = area.bottom - 18.0;
    let vol_y = hint_y - 36.0;
    let trans_y = vol_y - 68.0;
    let time_y = trans_y - 22.0;
    let seek_y = time_y - 22.0;

    // Seek Bar
    let seek_r = rect_f(area.left + 4.0, seek_y, aw - 8.0, 20.0);
    *s.seek_rect_out = seek_r;
    let frac = if s.dur_ms > 0 {
        (s.pos_ms as f32 / s.dur_ms as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    draw_slider(rt, seek_r, frac, t, rtl, *s.hover_target == HitTarget::SeekBar, true);
    s.hits.push(HitRect {
        rect: seek_r,
        target: HitTarget::SeekBar,
    });

    // Hover timestamp preview tooltip above seek bar
    if let Some(hf) = s.seek_hover_frac {
        if s.dur_ms > 0 {
            let preview_ms = (s.dur_ms as f32 * hf) as f64 / 1000.0;
            let tip = fmt_time(preview_ms);
            let hx = if rtl {
                seek_r.right - (seek_r.right - seek_r.left) * hf
            } else {
                seek_r.left + (seek_r.right - seek_r.left) * hf
            };
            let tip_r = rect_f((hx - 26.0).clamp(area.left, area.right - 52.0), seek_y - 24.0, 52.0, 20.0);
            fill_rounded_rect(rt, tip_r, 6.0, t.panel2);
            draw_rounded_rect(rt, tip_r, 6.0, t.accent, 1.0);
            d2d.draw_text(rt, &tip, tip_r, 10.5, Weight::Bold, t.text, AlignH::Center, true, false, false);
        }
    }

    // Timestamps
    let pos_str = fmt_time(s.pos_ms as f64 / 1000.0);
    let dur_str = fmt_time(s.dur_ms as f64 / 1000.0);
    let left_t = if rtl { &dur_str } else { &pos_str };
    let right_t = if rtl { &pos_str } else { &dur_str };
    d2d.draw_text(rt, left_t, rect_f(area.left + 4.0, time_y, 70.0, 18.0), 11.0, Weight::Normal, t.dim, AlignH::Leading, true, false, false);
    d2d.draw_text(rt, right_t, rect_f(area.right - 74.0, time_y, 70.0, 18.0), 11.0, Weight::Normal, t.dim, AlignH::Trailing, true, false, false);

    // Transport buttons
    let b_shuf = rect_f(cx - 122.0, trans_y + 10.0, 38.0, 38.0);
    let b_prev = rect_f(cx - 76.0, trans_y + 7.0, 44.0, 44.0);
    let b_play = rect_f(cx - 28.0, trans_y, 56.0, 56.0);
    let b_next = rect_f(cx + 32.0, trans_y + 7.0, 44.0, 44.0);
    let b_rep = rect_f(cx + 84.0, trans_y + 10.0, 38.0, 38.0);

    let rep_icon = if s.cfg.repeat == RepeatMode::One {
        IconKind::RepeatOne
    } else {
        IconKind::Repeat
    };
    let prev_icon = if rtl { IconKind::Next } else { IconKind::Prev };
    let next_icon = if rtl { IconKind::Prev } else { IconKind::Next };

    draw_circle_icon_btn(d2d, rt, b_shuf, IconKind::Shuffle, t, s.cfg.shuffle, *s.hover_target == HitTarget::Shuffle, false);
    draw_circle_icon_btn(d2d, rt, b_prev, prev_icon, t, false, *s.hover_target == HitTarget::Prev, false);
    draw_circle_icon_btn(
        d2d,
        rt,
        b_play,
        if s.is_playing { IconKind::Pause } else { IconKind::Play },
        t,
        true,
        *s.hover_target == HitTarget::PlayPause,
        true,
    );
    draw_circle_icon_btn(d2d, rt, b_next, next_icon, t, false, *s.hover_target == HitTarget::Next, false);
    draw_circle_icon_btn(d2d, rt, b_rep, rep_icon, t, s.cfg.repeat != RepeatMode::Off, *s.hover_target == HitTarget::Repeat, false);

    s.hits.push(HitRect { rect: b_shuf, target: HitTarget::Shuffle });
    s.hits.push(HitRect { rect: b_prev, target: HitTarget::Prev });
    s.hits.push(HitRect { rect: b_play, target: HitTarget::PlayPause });
    s.hits.push(HitRect { rect: b_next, target: HitTarget::Next });
    s.hits.push(HitRect { rect: b_rep, target: HitTarget::Repeat });

    // Volume row
    let mute_r = rect_f(cx - 106.0, vol_y, 32.0, 32.0);
    let vol_icon = if s.cfg.muted || s.cfg.volume == 0 {
        IconKind::Mute
    } else if s.cfg.volume < 45 {
        IconKind::VolumeLow
    } else {
        IconKind::VolumeHigh
    };
    draw_circle_icon_btn(d2d, rt, mute_r, vol_icon, t, s.cfg.muted, *s.hover_target == HitTarget::Mute, false);
    s.hits.push(HitRect { rect: mute_r, target: HitTarget::Mute });

    let vol_slider = rect_f(cx - 66.0, vol_y + 6.0, 128.0, 20.0);
    *s.volume_rect_out = vol_slider;
    draw_slider(
        rt,
        vol_slider,
        if s.cfg.muted { 0.0 } else { s.cfg.volume as f32 / 100.0 },
        t,
        false,
        *s.hover_target == HitTarget::VolumeBar,
        false,
    );
    s.hits.push(HitRect { rect: vol_slider, target: HitTarget::VolumeBar });

    let vol_lbl = format!("{}%", s.cfg.volume);
    d2d.draw_text(rt, &vol_lbl, rect_f(cx + 68.0, vol_y, 44.0, 32.0), 11.2, Weight::Normal, t.dim, AlignH::Leading, true, false, false);

    // Shortcuts footer hint
    d2d.draw_text(rt, Tr::get(s.lang, "hint_shortcuts"), rect_f(area.left, hint_y, aw, 18.0), 10.2, Weight::Normal, t.dim, AlignH::Center, true, false, rtl);
    let _ = speed_lbl;
}

fn render_equalizer(
    d2d: &mut D2dContext,
    rt: &ID2D1RenderTarget,
    s: &mut UiSnapshot,
    area: D2D_RECT_F,
    rtl: bool,
) {
    let t = s.theme;
    let aw = area.right - area.left;
    let mut cy = area.top + 4.0;

    // Header: Title + Enable Toggle + Reset
    d2d.draw_text(
        rt,
        Tr::get(s.lang, "eq_title"),
        rect_f(area.left, cy, aw - 130.0, 26.0),
        13.5,
        Weight::Bold,
        t.text,
        AlignH::Leading,
        true,
        false,
        rtl,
    );
    let tog_r = rect_f(area.right - 122.0, cy, 62.0, 26.0);
    fill_rounded_rect(rt, tog_r, 13.0, if s.cfg.eq_enabled { t.accent } else { t.panel2 });
    draw_rounded_rect(rt, tog_r, 13.0, t.border, 1.0);
    d2d.draw_text(
        rt,
        Tr::get(s.lang, "eq_enabled"),
        tog_r,
        11.0,
        Weight::Bold,
        if s.cfg.eq_enabled { t.on_accent } else { t.dim },
        AlignH::Center,
        true,
        false,
        rtl,
    );
    s.hits.push(HitRect { rect: tog_r, target: HitTarget::EqToggle });

    let rst_r = rect_f(area.right - 54.0, cy, 54.0, 26.0);
    fill_rounded_rect(rt, rst_r, 10.0, t.panel2);
    draw_rounded_rect(rt, rst_r, 10.0, t.border, 1.0);
    d2d.draw_text(rt, Tr::get(s.lang, "eq_reset"), rst_r, 11.0, Weight::SemiBold, t.text, AlignH::Center, true, false, rtl);
    s.hits.push(HitRect { rect: rst_r, target: HitTarget::EqReset });
    cy += 34.0;

    // Preset chips (4 per row)
    let cols = 4;
    let gap = 6.0;
    let chip_w = (aw - gap * (cols as f32 - 1.0)) / cols as f32;
    for (idx, &key) in PRESET_KEYS.iter().enumerate() {
        let r = idx / cols;
        let c = idx % cols;
        let cr = rect_f(area.left + c as f32 * (chip_w + gap), cy + r as f32 * 30.0, chip_w, 24.0);
        let active = s.cfg.eq_preset == key;
        fill_rounded_rect(rt, cr, 8.0, if active { t.accent.with_alpha(45) } else { t.panel2 });
        draw_rounded_rect(rt, cr, 8.0, if active { t.accent } else { t.border }, 1.0);
        d2d.draw_text(
            rt,
            Tr::preset_name(s.lang, key),
            cr,
            10.2,
            if active { Weight::Bold } else { Weight::Normal },
            if active { t.accent } else { t.dim },
            AlignH::Center,
            true,
            false,
            rtl,
        );
        s.hits.push(HitRect { rect: cr, target: HitTarget::EqPreset(idx) });
    }
    cy += 68.0;

    // 11 vertical sliders: Preamp + 10 EQ bands
    let slider_area_h = (area.bottom - cy - 120.0).clamp(110.0, 210.0);
    let col_w = aw / 11.0;

    for i in 0..11 {
        let bx = area.left + i as f32 * col_w;
        let track_cx = bx + col_w * 0.5;
        let top_y = cy + 16.0;
        let bot_y = cy + slider_area_h - 18.0;
        let track_h = (bot_y - top_y).max(40.0);
        let hit_r = rect_f(bx + 2.0, top_y - 4.0, col_w - 4.0, track_h + 8.0);

        let val_db = if i == 0 {
            *s.eq_preamp_rect_out = hit_r;
            s.cfg.eq_preamp_db
        } else {
            s.eq_band_rects_out[i - 1] = hit_r;
            s.cfg.eq_bands_db[i - 1]
        };

        // Top dB readout
        let db_str = if val_db.abs() < 0.05 {
            "0".to_string()
        } else {
            let s = format!("{:+.1}", val_db);
            s.strip_suffix(".0").unwrap_or(&s).to_string()
        };
        d2d.draw_text(
            rt,
            &db_str,
            rect_f(bx, cy - 2.0, col_w, 14.0),
            9.5,
            Weight::Normal,
            if val_db.abs() > 0.2 { t.accent } else { t.dim },
            AlignH::Center,
            true,
            false,
            false,
        );

        // Track groove
        let groove = rect_f(track_cx - 2.5, top_y, 5.0, track_h);
        fill_rounded_rect(rt, groove, 2.5, t.panel2);
        let mid_y = top_y + track_h * 0.5;
        fill_rounded_rect(rt, rect_f(track_cx - 6.0, mid_y - 0.5, 12.0, 1.0), 0.5, t.border);

        let norm = ((val_db + 12.0) / 24.0).clamp(0.0, 1.0);
        let knob_y = bot_y - norm * track_h;
        let fill_top = knob_y.min(mid_y);
        let fill_h = (knob_y - mid_y).abs().max(2.0);
        fill_rounded_rect(
            rt,
            rect_f(track_cx - 2.5, fill_top, 5.0, fill_h),
            2.5,
            if s.cfg.eq_enabled { t.accent } else { t.dim },
        );
        fill_circle(rt, track_cx, knob_y, 6.0, if s.cfg.eq_enabled { t.accent } else { t.dim });
        draw_circle(rt, track_cx, knob_y, 6.0, t.panel, 1.5);

        let lbl = if i == 0 { "Pre" } else { EQ_LABELS[i - 1] };
        d2d.draw_text(
            rt,
            lbl,
            rect_f(bx, bot_y + 4.0, col_w, 16.0),
            9.5,
            Weight::SemiBold,
            t.dim,
            AlignH::Center,
            true,
            false,
            false,
        );

        s.hits.push(HitRect {
            rect: hit_r,
            target: if i == 0 {
                HitTarget::EqPreamp
            } else {
                HitTarget::EqBand(i - 1)
            },
        });
    }

    // Bottom DSP settings: Crossfade + Speed + ReplayGain
    let mut by = cy + slider_area_h + 10.0;
    let cf_lbl = format!("{}: {:.1}s", Tr::get(s.lang, "crossfade"), s.cfg.crossfade_secs);
    d2d.draw_text(rt, &cf_lbl, rect_f(area.left, by, 130.0, 20.0), 11.5, Weight::SemiBold, t.text, AlignH::Leading, true, false, rtl);
    let cf_slider = rect_f(area.left + 132.0, by, (aw - 134.0).max(80.0), 20.0);
    *s.crossfade_rect_out = cf_slider;
    draw_slider(rt, cf_slider, (s.cfg.crossfade_secs / 8.0).clamp(0.0, 1.0), t, false, *s.hover_target == HitTarget::CrossfadeSlider, false);
    s.hits.push(HitRect { rect: cf_slider, target: HitTarget::CrossfadeSlider });

    by += 28.0;
    let speeds = [0.75_f32, 1.0, 1.25, 1.5];
    d2d.draw_text(rt, Tr::get(s.lang, "speed"), rect_f(area.left, by, 76.0, 24.0), 11.5, Weight::SemiBold, t.text, AlignH::Leading, true, false, rtl);
    for (idx, &sp) in speeds.iter().enumerate() {
        let sr = rect_f(area.left + 80.0 + idx as f32 * 52.0, by, 46.0, 24.0);
        let active = (s.cfg.playback_speed - sp).abs() < 0.03;
        fill_rounded_rect(rt, sr, 7.0, if active { t.accent } else { t.panel2 });
        d2d.draw_text(rt, &format!("{sp}x"), sr, 10.5, Weight::Bold, if active { t.on_accent } else { t.dim }, AlignH::Center, true, false, false);
        s.hits.push(HitRect { rect: sr, target: HitTarget::SpeedChip(idx) });
    }

    by += 32.0;
    let rg_r = rect_f(area.left, by, aw, 28.0);
    fill_rounded_rect(rt, rg_r, 9.0, if s.cfg.replay_gain { t.accent.with_alpha(35) } else { t.panel2 });
    draw_rounded_rect(rt, rg_r, 9.0, if s.cfg.replay_gain { t.accent } else { t.border }, 1.0);
    d2d.draw_text(
        rt,
        Tr::get(s.lang, "replay_gain"),
        rg_r,
        11.2,
        Weight::SemiBold,
        if s.cfg.replay_gain { t.accent } else { t.dim },
        AlignH::Center,
        true,
        false,
        rtl,
    );
    s.hits.push(HitRect { rect: rg_r, target: HitTarget::ReplayGainToggle });
}

fn render_lyrics(
    d2d: &mut D2dContext,
    rt: &ID2D1RenderTarget,
    s: &mut UiSnapshot,
    area: D2D_RECT_F,
    rtl: bool,
) {
    let t = s.theme;
    let Some(lyrics) = s.lyrics else {
        d2d.draw_text(
            rt,
            Tr::get(s.lang, "no_lyrics"),
            area,
            13.0,
            Weight::Normal,
            t.dim,
            AlignH::Center,
            true,
            true,
            rtl,
        );
        return;
    };
    if lyrics.lines.is_empty() {
        return;
    }

    let active_idx = if lyrics.synced {
        let mut best = 0usize;
        for (i, l) in lyrics.lines.iter().enumerate() {
            if let Some(ms) = l.time_ms {
                if ms <= s.pos_ms {
                    best = i;
                }
            }
        }
        Some(best)
    } else {
        None
    };

    let line_h = 34.0;
    let ah = area.bottom - area.top;
    let aw = area.right - area.left;
    let center_offset = if let Some(act) = active_idx {
        (act as f32 * line_h - ah * 0.42).max(0.0)
    } else {
        0.0
    };

    unsafe {
        rt.PushAxisAlignedClip(&area, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    }
    for (i, line) in lyrics.lines.iter().enumerate() {
        let ly = area.top + i as f32 * line_h - center_offset;
        if ly + line_h < area.top || ly > area.bottom {
            continue;
        }
        let lr = rect_f(area.left + 6.0, ly, aw - 12.0, line_h);
        let is_active = active_idx == Some(i);
        let hov = *s.hover_target == HitTarget::LyricLine(i);
        if is_active {
            fill_rounded_rect(rt, lr, 9.0, t.accent.with_alpha(30));
        } else if hov && line.time_ms.is_some() {
            fill_rounded_rect(rt, lr, 9.0, t.panel2);
        }
        let line_rtl = line.text.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) || rtl;
        d2d.draw_text(
            rt,
            if line.text.is_empty() { "· · ·" } else { &line.text },
            lr,
            if is_active { 14.5 } else { 12.5 },
            if is_active { Weight::Bold } else { Weight::Normal },
            if is_active { t.accent } else { t.dim },
            AlignH::Center,
            true,
            false,
            line_rtl,
        );
        if line.time_ms.is_some() {
            s.hits.push(HitRect {
                rect: lr,
                target: HitTarget::LyricLine(i),
            });
        }
    }
    unsafe {
        rt.PopAxisAlignedClip();
    }
}

fn render_mini_player(
    d2d: &mut D2dContext,
    rt: &ID2D1RenderTarget,
    s: &mut UiSnapshot,
    rtl: bool,
) {
    let t = s.theme;
    let card = rect_f(10.0, 10.0, s.w - 20.0, s.h - 20.0);
    fill_rounded_rect(rt, card, 16.0, t.panel);
    draw_rounded_rect(rt, card, 16.0, t.border, 1.0);

    let cx = card.left;
    let cw = card.right - card.left;
    let art_sz = 72.0;
    let art_r = mrect(cx + 14.0, card.top + 14.0, art_sz, art_sz, cx, cw, rtl);
    let acx = (art_r.left + art_r.right) * 0.5;
    let acy = (art_r.top + art_r.bottom) * 0.5;

    let hero_bmp = s
        .current_track
        .and_then(|tr| s.art_cache.get_hero(&tr.path).map(|img| (tr.path.clone(), img)))
        .and_then(|(path, img)| d2d.get_or_upload_hero(rt, &path, &img));
    if let Some(bmp) = hero_bmp {
        draw_bitmap_circle(&d2d.factory, rt, &bmp, acx, acy, art_sz * 0.5);
    } else {
        fill_radial_circle(rt, acx, acy, art_sz * 0.5, t.accent, t.accent2);
        draw_icon(&d2d.factory, rt, rect_f(acx - 14.0, acy - 14.0, 28.0, 28.0), IconKind::Note, t.on_accent, 1.8);
    }

    let title = s.current_track.map(|tr| tr.display_title()).unwrap_or_else(|| Tr::get(s.lang, "nothing_playing"));
    let artist = s.current_track.map(|tr| tr.display_artist(Tr::get(s.lang, "unknown_artist"))).unwrap_or("");
    let tx = cx + 98.0;
    let tw = (cw - 245.0).max(80.0);
    d2d.draw_text(rt, title, mrect(tx, card.top + 16.0, tw, 24.0, cx, cw, rtl), 15.0, Weight::Bold, t.text, AlignH::Leading, true, false, rtl);
    d2d.draw_text(rt, artist, mrect(tx, card.top + 42.0, tw, 20.0, cx, cw, rtl), 12.0, Weight::Normal, t.accent, AlignH::Leading, true, false, rtl);

    // Controls: Prev, Play/Pause, Next, Pin, Expand
    let prev_r = mrect(cx + cw - 150.0, card.top + 18.0, 34.0, 34.0, cx, cw, rtl);
    let play_r = mrect(cx + cw - 112.0, card.top + 14.0, 42.0, 42.0, cx, cw, rtl);
    let next_r = mrect(cx + cw - 66.0, card.top + 18.0, 34.0, 34.0, cx, cw, rtl);
    let exp_r = mrect(cx + cw - 30.0, card.top + 8.0, 22.0, 22.0, cx, cw, rtl);

    draw_circle_icon_btn(d2d, rt, prev_r, if rtl { IconKind::Next } else { IconKind::Prev }, t, false, *s.hover_target == HitTarget::Prev, false);
    draw_circle_icon_btn(d2d, rt, play_r, if s.is_playing { IconKind::Pause } else { IconKind::Play }, t, true, *s.hover_target == HitTarget::PlayPause, true);
    draw_circle_icon_btn(d2d, rt, next_r, if rtl { IconKind::Prev } else { IconKind::Next }, t, false, *s.hover_target == HitTarget::Next, false);
    draw_circle_icon_btn(d2d, rt, exp_r, IconKind::MiniPlayer, t, false, *s.hover_target == HitTarget::MiniExpand, false);

    s.hits.push(HitRect { rect: prev_r, target: HitTarget::Prev });
    s.hits.push(HitRect { rect: play_r, target: HitTarget::PlayPause });
    s.hits.push(HitRect { rect: next_r, target: HitTarget::Next });
    s.hits.push(HitRect { rect: exp_r, target: HitTarget::MiniExpand });

    // Seek Bar at bottom
    let seek_r = rect_f(cx + 16.0, card.bottom - 38.0, cw - 32.0, 18.0);
    *s.seek_rect_out = seek_r;
    let frac = if s.dur_ms > 0 { (s.pos_ms as f32 / s.dur_ms as f32).clamp(0.0, 1.0) } else { 0.0 };
    draw_slider(rt, seek_r, frac, t, rtl, *s.hover_target == HitTarget::SeekBar, true);
    s.hits.push(HitRect { rect: seek_r, target: HitTarget::SeekBar });

    let pos_str = fmt_time(s.pos_ms as f64 / 1000.0);
    let dur_str = fmt_time(s.dur_ms as f64 / 1000.0);
    d2d.draw_text(rt, &pos_str, rect_f(cx + 16.0, card.bottom - 20.0, 60.0, 16.0), 10.5, Weight::Normal, t.dim, AlignH::Leading, true, false, false);
    d2d.draw_text(rt, &dur_str, rect_f(cx + cw - 76.0, card.bottom - 20.0, 60.0, 16.0), 10.5, Weight::Normal, t.dim, AlignH::Trailing, true, false, false);
}

fn draw_circle_icon_btn(
    d2d: &mut D2dContext,
    rt: &ID2D1RenderTarget,
    rect: D2D_RECT_F,
    icon: IconKind,
    t: Theme,
    active: bool,
    hovered: bool,
    filled_accent: bool,
) {
    let w = rect.right - rect.left;
    let cx = (rect.left + rect.right) * 0.5;
    let cy = (rect.top + rect.bottom) * 0.5;
    let r = w * 0.5;

    if filled_accent {
        fill_radial_circle(rt, cx, cy, r - 1.0, t.accent, t.accent2);
        if hovered {
            fill_circle(rt, cx, cy, r - 1.0, Color::rgba(255, 255, 255, 36));
        }
    } else if hovered || active {
        fill_circle(rt, cx, cy, r, if active { t.accent.with_alpha(38) } else { t.border });
    }

    let ico_color = if filled_accent {
        t.on_accent
    } else if active {
        t.accent
    } else if hovered {
        t.text
    } else {
        t.dim
    };
    let ico_sz = w * 0.50;
    draw_icon(
        &d2d.factory,
        rt,
        rect_f(cx - ico_sz * 0.5, cy - ico_sz * 0.5, ico_sz, ico_sz),
        icon,
        ico_color,
        1.8,
    );
}

fn draw_slider(
    rt: &ID2D1RenderTarget,
    rect: D2D_RECT_F,
    frac: f32,
    t: Theme,
    rtl: bool,
    hovered: bool,
    thick: bool,
) {
    let frac = frac.clamp(0.0, 1.0);
    let cy = (rect.top + rect.bottom) * 0.5;
    let gh = if thick { 6.5 } else { 5.0 };
    let w = (rect.right - rect.left).max(1.0);
    let groove = rect_f(rect.left, cy - gh * 0.5, w, gh);
    fill_rounded_rect(rt, groove, gh * 0.5, t.panel2);
    draw_rounded_rect(rt, groove, gh * 0.5, t.border, 0.8);

    let fill_w = w * frac;
    let fill_r = if rtl {
        rect_f(rect.right - fill_w, cy - gh * 0.5, fill_w, gh)
    } else {
        rect_f(rect.left, cy - gh * 0.5, fill_w, gh)
    };
    if fill_w > 1.0 {
        fill_linear_gradient_rounded(
            rt,
            fill_r,
            gh * 0.5,
            t.accent2,
            t.accent,
            Vector2 { X: fill_r.left, Y: cy },
            Vector2 { X: fill_r.right, Y: cy },
        );
    }

    let knob_x = if rtl { rect.right - fill_w } else { rect.left + fill_w };
    let kr = if hovered { if thick { 7.5 } else { 6.5 } } else { if thick { 6.0 } else { 5.2 } };
    fill_circle(rt, knob_x, cy, kr, if hovered { Color::rgb(255, 255, 255) } else { t.accent });
    draw_circle(rt, knob_x, cy, kr, t.panel, 1.5);
}
