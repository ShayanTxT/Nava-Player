pub struct Tr;

impl Tr {
    pub fn get(lang: &str, key: &'static str) -> &'static str {
        let is_fa = lang == "fa";
        match key {
            "app_name" => if is_fa { "نوا" } else { "Nava" },
            "window_title" => if is_fa { "نوا — پخش‌کننده موسیقی" } else { "Nava Player" },
            "app_tagline" => if is_fa { "نسخه ۲ · بومی و فوق‌سبک" } else { "v2 · Native & Ultra-Light" },
            "choose_folder" => if is_fa { "افزودن پوشه" } else { "Add folder" },
            "replace_folder" => if is_fa { "انتخاب پوشه" } else { "Choose folder" },
            "rescan" => if is_fa { "اسکن مجدد کتابخانه" } else { "Rescan library" },
            "search_placeholder" => if is_fa { "جست‌وجو در آهنگ، هنرمند، آلبوم..." } else { "Search songs, artists, albums..." },
            "now_playing" => if is_fa { "در حال پخش" } else { "NOW PLAYING" },
            "nothing_playing" => if is_fa { "چیزی در حال پخش نیست" } else { "Nothing playing" },
            "pick_a_song" => if is_fa { "از فهرست یک آهنگ انتخاب کن" } else { "Pick a track from your library" },
            "empty_library" => if is_fa { "هنوز پوشه‌ای اضافه نشده" } else { "No music folders added yet" },
            "empty_library_hint" => if is_fa { "روی «افزودن پوشه» بزن یا پوشه و فایل صوتی را اینجا بکش و رها کن" } else { "Click “Add folder” or drag & drop folders / tracks right here" },
            "scanning" => if is_fa { "در حال خواندن کتابخانه..." } else { "Scanning library..." },
            "unknown_artist" => if is_fa { "هنرمند نامشخص" } else { "Unknown Artist" },
            "unknown_album" => if is_fa { "آلبوم نامشخص" } else { "Unknown Album" },
            "tab_tracks" => if is_fa { "آهنگ‌ها" } else { "Tracks" },
            "tab_albums" => if is_fa { "آلبوم‌ها" } else { "Albums" },
            "tab_artists" => if is_fa { "هنرمندان" } else { "Artists" },
            "tab_favorites" => if is_fa { "علاقه‌مندی" } else { "Favorites" },
            "tab_playlists" => if is_fa { "پلی‌لیست" } else { "Playlists" },
            "tab_queue" => if is_fa { "صف پخش" } else { "Queue" },
            "play" => if is_fa { "پخش" } else { "Play" },
            "pause" => if is_fa { "توقف" } else { "Pause" },
            "next" => if is_fa { "بعدی" } else { "Next" },
            "prev" => if is_fa { "قبلی" } else { "Previous" },
            "shuffle" => if is_fa { "پخش تصادفی (Ctrl+S)" } else { "Shuffle (Ctrl+S)" },
            "repeat_off" => if is_fa { "بدون تکرار" } else { "Repeat off" },
            "repeat_all" => if is_fa { "تکرار همه" } else { "Repeat all" },
            "repeat_one" => if is_fa { "تکرار همین آهنگ" } else { "Repeat one" },
            "mute" => if is_fa { "بی‌صدا" } else { "Mute" },
            "favorite" => if is_fa { "علاقه‌مندی" } else { "Favorite" },
            "theme" => if is_fa { "پوسته" } else { "Theme" },
            "menu" => if is_fa { "منو و تنظیمات" } else { "Menu & Settings" },
            "always_on_top" => if is_fa { "همیشه روی بقیه پنجره‌ها" } else { "Always on top" },
            "mini_player" => if is_fa { "حالت مینی‌پلیر (Ctrl+M)" } else { "Mini-player mode (Ctrl+M)" },
            "full_player" => if is_fa { "بازگشت به حالت کامل" } else { "Back to full view" },
            "equalizer" => if is_fa { "اکولایزر و صدا (Ctrl+E)" } else { "Equalizer & Audio (Ctrl+E)" },
            "lyrics" => if is_fa { "متن آهنگ (Ctrl+L)" } else { "Lyrics (Ctrl+L)" },
            "visualizer" => if is_fa { "ویژوالایزر طیف صدا" } else { "Spectrum visualizer" },
            "autostart" => if is_fa { "اجرای خودکار با ویندوز" } else { "Run at Windows startup" },
            "close_to_tray" => if is_fa { "بستن = ماندن در پس‌زمینه" } else { "Close = keep playing in tray" },
            "include_subfolders" => if is_fa { "خواندن زیرپوشه‌ها" } else { "Include subfolders" },
            "replay_gain" => if is_fa { "تنظیم خودکار بلندی صدا (ReplayGain)" } else { "Loudness normalization (ReplayGain)" },
            "language" => if is_fa { "زبان / Language" } else { "Language / زبان" },
            "output_device" => if is_fa { "خروجی صدا" } else { "Audio output device" },
            "default_device" => if is_fa { "پیش‌فرض ویندوز" } else { "System default" },
            "sleep_timer" => if is_fa { "تایمر خواب" } else { "Sleep timer" },
            "sleep_off" => if is_fa { "خاموش" } else { "Off" },
            "sleep_after_track" => if is_fa { "بعد از این آهنگ" } else { "After current track" },
            "about" => if is_fa { "درباره نوا ۲" } else { "About Nava v2" },
            "quit" => if is_fa { "خروج کامل" } else { "Quit" },
            "show_window" => if is_fa { "نمایش پنجره" } else { "Show window" },
            "hide_window" => if is_fa { "پنهان در سینی" } else { "Hide to tray" },
            "tray_hint" => if is_fa { "نوا در سینی سیستم می‌ماند و مصرف رم آن به کمتر از ۱۰ مگابایت کاهش می‌یابد." } else { "Nava stays in the tray using minimal memory. Right-click tray icon to quit." },
            "open_in_explorer" => if is_fa { "نمایش در پوشه" } else { "Show in Explorer" },
            "play_now" => if is_fa { "پخش کن" } else { "Play now" },
            "play_next" => if is_fa { "پخش به‌عنوان آهنگ بعدی" } else { "Play next" },
            "add_to_queue" => if is_fa { "افزودن به صف پخش" } else { "Add to queue" },
            "add_to_playlist" => if is_fa { "افزودن به پلی‌لیست" } else { "Add to playlist" },
            "new_playlist" => if is_fa { "ساخت پلی‌لیست جدید..." } else { "New playlist..." },
            "new_playlist_prompt" => if is_fa { "نام پلی‌لیست جدید:" } else { "New playlist name:" },
            "delete_playlist" => if is_fa { "حذف پلی‌لیست" } else { "Delete playlist" },
            "export_m3u" => if is_fa { "خروجی M3U..." } else { "Export M3U..." },
            "import_m3u" => if is_fa { "ورود پلی‌لیست M3U..." } else { "Import M3U..." },
            "remove_from_list" => if is_fa { "حذف از فهرست" } else { "Remove from list" },
            "remove_folder" => if is_fa { "حذف پوشه از کتابخانه" } else { "Remove folder" },
            "manage_folders" => if is_fa { "پوشه‌های کتابخانه" } else { "Library folders" },
            "sort_by" => if is_fa { "مرتب‌سازی" } else { "Sort by" },
            "sort_folder" => if is_fa { "پوشه و آلبوم" } else { "Folder & Album" },
            "sort_title" => if is_fa { "عنوان" } else { "Title" },
            "sort_artist" => if is_fa { "هنرمند" } else { "Artist" },
            "sort_album" => if is_fa { "آلبوم" } else { "Album" },
            "sort_duration" => if is_fa { "مدت‌زمان" } else { "Duration" },
            "sort_plays" => if is_fa { "تعداد پخش" } else { "Most played" },
            "sort_recent" => if is_fa { "تاریخ فایل" } else { "File modified" },
            "eq_title" => if is_fa { "اکولایزر ۱۰ بانده و تنظیمات صدا" } else { "10-Band Equalizer & Audio DSP" },
            "eq_enabled" => if is_fa { "فعال" } else { "Enabled" },
            "eq_reset" => if is_fa { "ریست" } else { "Reset" },
            "eq_preamp" => if is_fa { "پری‌امپ" } else { "Preamp" },
            "crossfade" => if is_fa { "کراس‌فید" } else { "Crossfade" },
            "speed" => if is_fa { "سرعت پخش" } else { "Speed" },
            "no_lyrics" => if is_fa { "متن ترانه‌ای برای این آهنگ پیدا نشد.\nفایل .lrc هم‌نام کنار آهنگ یا تگ متن داخل فایل را پشتیبانی می‌کند." } else { "No lyrics found for this track.\nSupports sidecar .lrc files and embedded lyrics tags." },
            "no_favorites" => if is_fa { "هنوز آهنگی را علاقه‌مند نکرده‌ای (روی آیکون قلب بزن)." } else { "No favorite tracks yet. Click the heart icon on any track." },
            "no_playlists" => if is_fa { "هنوز پلی‌لیستی نساخته‌ای — دکمه «+ پلی‌لیست جدید» را بزن." } else { "No playlists yet — click “+ New playlist” to create one." },
            "clear_queue" => if is_fa { "پاک کردن صف" } else { "Clear queue" },
            "back" => if is_fa { "بازگشت" } else { "Back" },
            "hint_shortcuts" => if is_fa { "Space پخش/توقف · ← → جابه‌جایی · Ctrl+E اکولایزر · Ctrl+L متن · Ctrl+M مینی" } else { "Space play/pause · ← → seek · Ctrl+E EQ · Ctrl+L lyrics · Ctrl+M mini" },
            _ => key,
        }
    }

    pub fn tracks_summary(lang: &str, count: usize, total_secs: u64, filtered: Option<usize>) -> String {
        let dur = fmt_duration_long(total_secs);
        if lang == "fa" {
            match filtered {
                Some(f) if f != count => format!("{f} از {count} آهنگ  ·  کل: {dur}"),
                _ => format!("{count} آهنگ  ·  کل: {dur}"),
            }
        } else {
            match filtered {
                Some(f) if f != count => format!("{f} / {count} tracks  ·  Total: {dur}"),
                _ => format!("{count} tracks  ·  Total: {dur}"),
            }
        }
    }

    pub fn preset_name(lang: &str, preset: &str) -> &'static str {
        let fa = lang == "fa";
        match preset {
            "flat" => if fa { "عادی (Flat)" } else { "Flat" },
            "cozy" => if fa { "گرم و دلنشین" } else { "Warm Cozy" },
            "bass" => if fa { "باس قوی" } else { "Bass Boost" },
            "vocal" => if fa { "وضوح صدا" } else { "Vocal Clarity" },
            "electronic" => if fa { "الکترونیک" } else { "Electronic" },
            "acoustic" => if fa { "آکوستیک" } else { "Acoustic" },
            "late_night" => if fa { "شبانه" } else { "Late Night" },
            _ => if fa { "سفارشی" } else { "Custom" },
        }
    }
}

pub fn fmt_time(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn fmt_duration_long(total: u64) -> String {
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}
