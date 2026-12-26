%global debug_package %{nil}

Name:           sadeem-paint
Version:        %{?pkg_version}%{!?pkg_version:1.0.0}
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
* Sat Dec 26 2026 Sadeem OS <saifdiv432@users.noreply.github.com> - 1.0.0-1
- Initial standalone v1.0.0 release of Sadeem Paint in Rust + GTK4/Libadwaita
