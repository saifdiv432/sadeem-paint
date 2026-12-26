%global debug_package %{nil}

Name:           sadeem-paint
Version:        %{?pkg_version}%{!?pkg_version:1.3.1}
Release:        1
Summary:        Sadeem Paint — Native Rust + GTK4/Libadwaita Drawing & Image Editing Studio
License:        GPL-3.0-or-later
URL:            https://github.com/saifdiv432/sadeem-paint
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  rust
BuildRequires:  cargo
BuildRequires:  gcc
BuildRequires:  pkgconfig(gtk4)
BuildRequires:  pkgconfig(libadwaita-1)
BuildRequires:  pkgconfig(cairo)
BuildRequires:  pkgconfig(pangocairo)
BuildRequires:  onnxruntime-devel

Requires:       gtk4
Requires:       libadwaita
Requires:       cairo
Requires:       pango
Requires:       onnxruntime
Requires:       hicolor-icon-theme

%description
Sadeem Paint (رسّام سديم) is a fast, native Rust + GTK4/Libadwaita painting
and image editing studio for Sadeem OS. It features a multi-layer compositing
engine with blend modes, tile-based Undo/Redo, 12 brush engines, 22 live
editable vector shapes, full Arabic/RTL Pango text rendering, rectangular/lasso/
magic-wand selections, flood fill & gradients, resize/skew/crop/filters,
one-click background removal, and OpenRaster (.ora) lossless project support.

%prep
%setup -q

%build
cargo build --release --bin sadeem-paint

%install
install -D -m 0755 target/release/sadeem-paint %{buildroot}%{_bindir}/sadeem-paint
install -D -m 0644 usr/share/applications/org.sadeem.Paint.desktop %{buildroot}%{_datadir}/applications/org.sadeem.Paint.desktop
install -D -m 0644 usr/share/icons/hicolor/scalable/apps/org.sadeem.Paint.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/org.sadeem.Paint.svg
ln -sfn org.sadeem.Paint.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/sadeem-paint.svg

%post
gtk-update-icon-cache -f -t %{_datadir}/icons/hicolor >/dev/null 2>&1 || :
update-desktop-database %{_datadir}/applications >/dev/null 2>&1 || :

%postun
gtk-update-icon-cache -f -t %{_datadir}/icons/hicolor >/dev/null 2>&1 || :
update-desktop-database %{_datadir}/applications >/dev/null 2>&1 || :

%files
%license LICENSE
%doc README.md
%attr(0755,root,root) %{_bindir}/sadeem-paint
%{_datadir}/applications/org.sadeem.Paint.desktop
%{_datadir}/icons/hicolor/scalable/apps/org.sadeem.Paint.svg
%{_datadir}/icons/hicolor/scalable/apps/sadeem-paint.svg

%changelog
* Sun Dec 27 2026 Sadeem OS <saifdiv432@users.noreply.github.com> - 1.3.1-1
- Fix SIGABRT RefCell double-borrow crash when switching away from Text tool after typing
- Eliminate 120 Hz mouse-move layer/thumbnail rebuild bottleneck: decouple cursor/zoom updates from full UI sync, dirty-track layer panel & tab strip, render thumbnails directly via MemoryTexture without PNG round-trips or buffer clones
- Cache Cairo composite surface, Pango live text preview, Magic Eraser overlay surface, and repeating checkerboard pattern for smooth 60-120 FPS drawing and instant window maximize/resize

* Sat Dec 26 2026 Sadeem OS <saifdiv432@users.noreply.github.com> - 1.3.0-1
- Upgrade primary offline AI background removal to ORMBG-1024 (Apache 2.0, 85 MB, crisp foliage/trees/portraits on 8 GB RAM)
- Fix critical GTK4 Entry/gtk4::Text focus bug so typing in Arabic/RTL never triggers shortcuts or switches tools; Text tool now auto-creates dedicated Text layers
- Add safe Delete key & confirmation dialog for deleting layers, non-overlapping Libadwaita bottom action dock, instant 60 FPS precomputed Depth Bokeh preview, real tile-by-tile Real-ESRGAN progress, and content-hashed MobileSAM cache invalidation

* Sat Dec 26 2026 Sadeem OS <saifdiv432@users.noreply.github.com> - 1.2.0-1
- Add PDF & SVG export formats and full native Printing dialog (Ctrl+P) with custom Image Layout tab
- Fix IS-Net background removal on imported layers (crop to non-transparent bounds first) and LaMa border-snapped 2-pass inpainting
- Replace nested hamburger menu with Photoshop-style horizontal menu bar, custom 100%-localized compact tab strip, floating bottom contextual action dock, and unified Libadwaita 8px button geometry

* Sat Dec 26 2026 Sadeem OS <saifdiv432@users.noreply.github.com> - 1.1.0-1
- Fix MobileSAM 1024px coordinate alignment, LaMa aspect-preserving inpainting, and IS-Net edge defringing
- Add persistent AI Spinner overlay, Arabic/layout-independent keyboard shortcuts, Pro Export dialog, editable .ora save, Transform Layer (Ctrl+T), natural autohiding tabs, pure-fill GTK 4.20+ symbolic icons, and 8-handle Live Shape/Text resizing

* Sat Dec 26 2026 Sadeem OS <saifdiv432@users.noreply.github.com> - 1.0.0-1
- Initial standalone v1.0.0 release of Sadeem Paint in Rust + GTK4/Libadwaita
