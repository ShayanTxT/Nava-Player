<div dir="rtl">

# راهنمای ساخت فایل اجرایی مستقل `Nava.exe` (نسخه ۲.۰.۰)

[فارسی](HOWTO-build-exe.fa.md) · [English](HOWTO-build-exe.md)

**نوا پلیر ۲.۰** به صورت یک فایل تکی و کاملاً مستقل برای ویندوز ۶۴بیتی (**`5.57 MiB`**) کامپایل می‌شود و به هیچ پیش‌نیاز جانبی مثل پایتون یا کتابخانه‌های Qt نیازی ندارد.

---

## روش اول — دریافت فایل آماده از GitHub Actions یا Releases (بدون نیاز به ابزار)

1. در صفحه گیتهاب مخزن وارد بخش **Actions** شوید و روی **Build Windows EXE** بزنید (یا با تگ جدید مثل `v2.0.0` به صورت خودکار در **Releases** منتشر می‌شود).
2. پس از اتمام ساخت (`cargo test --locked` و `cargo build --release --locked`)، فایل **`Nava.exe`** را از بخش **Releases** یا **Artifacts** دانلود و اجرا کنید.

---

## روش دوم — ساخت یک‌کلیک روی سیستم شخصی با `build.bat`

### پیش‌نیازها
1. **کامپایلر Rust** (`x86_64-pc-windows-msvc`): از سایت [https://rustup.rs/](https://rustup.rs/) نصب کنید.
2. **Visual Studio C++ Build Tools** همراه با **Windows 10/11 SDK** (نصاب `rustup` در صورت نبودن به صورت خودکار راهنمایی نصب را نمایش می‌دهد).

### مراحل
1. وارد پوشه `Nava-Player` شوید و فایل **`build.bat`** را اجرا کنید.
2. اسکریپت به ترتیب:
   - تست‌های واحد (`cargo test`) را اجرا می‌کند
   - نسخه بهینه‌شده (`cargo build --release`) را کامپایل می‌کند
   - فایل نهایی را در مسیر **`dist\Nava.exe`** قرار می‌دهد.

---

## روش سوم — ساخت و بررسی دستی با Cargo

در ترمینال داخل پوشه `Nava-Player` دستورات زیر را اجرا کنید:

```powershell
# ۱. اجرای تست‌های واحد
cargo test --locked

# ۲. کامپایل نسخه نهایی بهینه‌شده
cargo build --release --locked

# ۳. بررسی خروجی‌های صدا، کدگشایی تست و مصرف رم پایه
.\target\release\Nava.exe --diagnose | Out-Host

# ۴. تست کامل پخش واقعی و آزادسازی رم در حالت سینی سیستم
.\target\release\Nava.exe --smoketest assets | Out-Host
```

> **نکته:** چون برنامه با `#![windows_subsystem = "windows"]` کامپایل شده، هنگام اجرا پنجره سیاه ترمینال باز نمی‌شود؛ در PowerShell برای دیدن خروجی `--diagnose` یا `--smoketest` می‌توانید از `| Out-Host` استفاده کنید.

---

## نحوه بسته‌بندی فایل اجرایی

- فایل **`build.rs`** آیکون `nava.ico`، اطلاعات نسخه `2.0.0.0` و فایل **`app.manifest`** (پشتیبانی از HiDPI دقیق PerMonitorV2) را مستقیماً درون `Nava.exe` قرار می‌دهد.
- تنظیمات `[profile.release]` در `Cargo.toml` با `opt-level = 3`، `lto = "thin"` و `strip = "symbols"` حجم نهایی را به **`5.57 MiB`** کاهش می‌دهد.
- برای انتقال برنامه کافی است همین یک فایل `Nava.exe` را کپی کنید؛ تنظیمات و کش کتابخانه در `%APPDATA%\NavaPlayer\` و `%LOCALAPPDATA%\NavaPlayer\` ذخیره می‌شوند.

</div>
