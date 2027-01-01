//! 100% 18-language + 4-RTL localization engine for Sadeem Paint.
//! Supported languages: en, ar, fr, es, de, tr, ru, pt, it, zh, hi, ur, ms, id, fa (incl. prs/fa_AF), ps, uz, tk.
//! RTL languages: ar, ur, fa, ps.

#![allow(dead_code)]

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Lang {
    En = 0,
    Ar = 1,
    Fr = 2,
    Es = 3,
    De = 4,
    Tr = 5,
    Ru = 6,
    Pt = 7,
    It = 8,
    Zh = 9,
    Hi = 10,
    Ur = 11,
    Ms = 12,
    Id = 13,
    Fa = 14,
    Ps = 15,
    Uz = 16,
    Tk = 17,
}

impl Lang {
    pub const ALL: &'static [Lang] = &[
        Lang::En, Lang::Ar, Lang::Fr, Lang::Es, Lang::De, Lang::Tr,
        Lang::Ru, Lang::Pt, Lang::It, Lang::Zh, Lang::Hi, Lang::Ur,
        Lang::Ms, Lang::Id, Lang::Fa, Lang::Ps, Lang::Uz, Lang::Tk,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en", Lang::Ar => "ar", Lang::Fr => "fr", Lang::Es => "es",
            Lang::De => "de", Lang::Tr => "tr", Lang::Ru => "ru", Lang::Pt => "pt",
            Lang::It => "it", Lang::Zh => "zh", Lang::Hi => "hi", Lang::Ur => "ur",
            Lang::Ms => "ms", Lang::Id => "id", Lang::Fa => "fa", Lang::Ps => "ps",
            Lang::Uz => "uz", Lang::Tk => "tk",
        }
    }

    pub fn is_rtl(self) -> bool {
        matches!(self, Lang::Ar | Lang::Ur | Lang::Fa | Lang::Ps)
    }

    pub fn from_locale(raw: &str) -> Self {
        let low = raw.trim().to_ascii_lowercase().replace('-', "_");
        let base = low.split('.').next().unwrap_or("").split('@').next().unwrap_or("");
        if base == "prs" || base.starts_with("prs_") || base == "fa_af" || base.starts_with("fa_af") {
            return Lang::Fa;
        }
        let primary = base.split('_').next().unwrap_or("");
        match primary {
            "ar" => Lang::Ar, "fr" => Lang::Fr, "es" => Lang::Es, "de" => Lang::De,
            "tr" => Lang::Tr, "ru" => Lang::Ru, "pt" => Lang::Pt, "it" => Lang::It,
            "zh" => Lang::Zh, "hi" => Lang::Hi, "ur" => Lang::Ur, "ms" => Lang::Ms,
            "id" => Lang::Id, "fa" => Lang::Fa, "ps" => Lang::Ps, "uz" => Lang::Uz,
            "tk" => Lang::Tk, _ => Lang::En,
        }
    }

    pub fn detect_system() -> Self {
        for var in ["SADEEM_PAINT_LANG", "LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
            if let Ok(val) = std::env::var(var) {
                let first = val.split(':').next().unwrap_or("").trim();
                if !first.is_empty() && !first.eq_ignore_ascii_case("c") && !first.eq_ignore_ascii_case("posix") {
                    return Self::from_locale(first);
                }
            }
        }
        Lang::En
    }
}

static CURRENT_LANG: AtomicU8 = AtomicU8::new(0);

pub fn init_system_lang() -> Lang {
    let l = Lang::detect_system();
    set_lang(l);
    l
}

pub fn set_lang(lang: Lang) {
    CURRENT_LANG.store(lang as u8, Ordering::Relaxed);
}

pub fn current_lang() -> Lang {
    let v = CURRENT_LANG.load(Ordering::Relaxed);
    Lang::ALL.get(v as usize).copied().unwrap_or(Lang::En)
}

pub fn is_rtl() -> bool {
    current_lang().is_rtl()
}

pub fn tr(key: StrKey) -> &'static str {
    tr_lang(current_lang(), key)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrKey {
    AppTitle,
    Untitled,
    NewCanvas,
    Open,
    Save,
    SaveAs,
    Export,
    ImportLayer,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
    InvertSelection,
    Deselect,
    Layers,
    AddLayer,
    DuplicateLayer,
    DeleteLayer,
    MoveLayerUp,
    MoveLayerDown,
    MergeDown,
    FlattenAll,
    BackgroundLayer,
    NewLayerName,
    Opacity,
    BlendMode,
    BlendNormal,
    BlendMultiply,
    BlendScreen,
    BlendOverlay,
    BlendDarken,
    BlendLighten,
    ToolMove,
    ToolSelectRect,
    ToolSelectLasso,
    ToolMagicWand,
    ToolBrush,
    ToolEraser,
    ToolFill,
    ToolGradient,
    ToolText,
    ToolShape,
    ToolEyedropper,
    ToolStepStamp,
    ToolBlurBrush,
    ToolCrop,
    ToolZoom,
    BrushPencil,
    BrushSoft,
    BrushCalligraphy1,
    BrushCalligraphy2,
    BrushAirbrush,
    BrushOil,
    BrushCrayon,
    BrushMarker,
    BrushWatercolor,
    BrushHighlighter,
    Size,
    Hardness,
    Tolerance,
    TransparentSelection,
    Outline,
    OutlineNone,
    OutlineSolid,
    OutlineDashed,
    OutlineDotted,
    FillStyle,
    FillNone,
    FillSolid,
    GradientLinear,
    GradientRadial,
    Color1,
    Color2,
    SwapColors,
    ResizeAndSkew,
    WidthPx,
    HeightPx,
    KeepAspect,
    SkewH,
    SkewV,
    Apply,
    Cancel,
    Crop,
    RotateCW,
    RotateCCW,
    Rotate180,
    FlipH,
    FlipV,
    RemoveBackground,
    AdjustColors,
    Brightness,
    Contrast,
    Saturation,
    Hue,
    Filters,
    GaussianBlur,
    Sharpen,
    InvertColors,
    Grayscale,
    Sepia,
    View,
    ShowRulers,
    ShowGrid,
    FitWindow,
    ResetZoom,
    TextPlaceholder,
    TextApply,
    TextOpaqueBg,
    Bold,
    Italic,
    Underline,
    ShapeLine,
    ShapeCurve,
    ShapeRect,
    ShapeRoundedRect,
    ShapeEllipse,
    ShapeTriangle,
    ShapeRightTriangle,
    ShapeDiamond,
    ShapePentagon,
    ShapeHexagon,
    ShapeArrowRight,
    ShapeArrowLeft,
    ShapeArrowUp,
    ShapeArrowDown,
    ShapeStar4,
    ShapeStar5,
    ShapeStar6,
    ShapeCalloutRect,
    ShapeCalloutOval,
    ShapeHeart,
    ShapeLightning,
    ShapePolygon,
    ResetCounter,
    About,
    AboutSummary,
    TransparentBg,
    WhiteBg,
    CommitShape,
    SavedOk,
    ErrorTitle,
    UnsavedTitle,
    UnsavedBody,
    Discard,
    // v2 Photoshop-Lite keys
    NewTab,
    OriginalProtectedTitle,
    OriginalProtectedBody,
    AddNewLayerAbove,
    UnlockOriginal,
    LayerMask,
    AddMask,
    AddMaskFromSelection,
    InvertMask,
    DeleteMask,
    EditingMaskHint,
    AddAdjustmentLayer,
    LightingAndColor,
    Exposure,
    Warmth,
    Shadows,
    Highlights,
    Vignette,
    LayerEffects,
    DropShadow,
    OuterGlow,
    OuterStroke,
    SelectionActive,
    CopyToNewLayer,
    BlurGaussian,
    BlurPixelate,
    BlurSmudge,
    Strength,
    ShapeOutlineOnly,
    ShapeFillOnly,
    ShapeBoth,
    ApplyCrop,
    CropFree,
    CropSquare,
    AiBgTitle,
    AiBgDesc,
    AiModelFast,
    AiModelPro,
    AiInstantMode,
    AiDownloadAndRun,
    AiDownloading,
    AiProcessing,
    AiDoneMask,
    // v3 Full Bundled AI Studio keys
    ToolSmartSelect,
    ToolMagicEraser,
    AiStudioMenu,
    AiMagicEraseApply,
    AiMagicEraseClear,
    AiMagicEraseHint,
    AiMagicEraseDone,
    AiUpscaleTitle,
    AiUpscaleDesc,
    AiUpscale2x,
    AiUpscale4x,
    AiUpscaleDone,
    AiBokehTitle,
    AiBokehDesc,
    AiFocusDepth,
    AiFocusRange,
    AiBlurIntensity,
    AiBokehDone,
    AiSmartSelectHint,
    AiSmartSelectDone,
    AiComputingDepth,
    AiEncodingImage,
    // v4 Photoshop/Photopea polish keys (Menus, Project Save, Pro Export, Transform Layer, AI Loading)
    MenuFile,
    MenuEdit,
    MenuImage,
    MenuLayer,
    MenuFilters,
    SaveProject,
    ExportImage,
    ExportFormat,
    ExportQuality,
    ExportScale,
    EstimatedSize,
    EditableProjectOra,
    TransformLayer,
    ScalePercent,
    RotationDeg,
    // v5 Horizontal Menus, Custom Localized Tabs, PDF/SVG, Native Print, Bottom Action Dock
    CloseTab,
    MenuAi,
    Print,
    PrintLayoutTab,
    PrintScaleMode,
    PrintFitPage,
    PrintFillPage,
    PrintOriginalSize,
    PrintCenterPage,
    PrintDone,
    PdfDocument,
    SvgDocument,
    // v6 Safe Delete Confirmation & Clean Text Layer Name
    ConfirmDeleteLayerTitle,
    ConfirmDeleteLayerBody,
    TextLayerPrefix,
    // v7 Redesign (Phase C)
    MenuSelect,
    InspectorAi,
    ResetAll,
    LayerOpacity,
    LayerTagAdj,
    LayerTagMask,
    LayerTagLocked,
    MoreOptions,
    AiLocalNote,
    AiStart,
    AiRun,
    AiAdjust,
    AiUpscaleVerb,
    RenameLayer,
    BlendDisabledAdjHint,
    FxDisabledAdjHint,
    FormatNotePng,
    FormatNoteJpg,
    FormatNoteWebp,
    FormatNoteOra,
    FormatNoteSvg,
    FormatNotePdf,
    ZoomHint,
    EyedropperHint,
}

impl StrKey {
    pub const ALL: &'static [StrKey] = &[
        StrKey::AppTitle, StrKey::Untitled, StrKey::NewCanvas, StrKey::Open, StrKey::Save,
        StrKey::SaveAs, StrKey::Export, StrKey::ImportLayer, StrKey::Undo, StrKey::Redo,
        StrKey::Cut, StrKey::Copy, StrKey::Paste, StrKey::Delete, StrKey::SelectAll,
        StrKey::InvertSelection, StrKey::Deselect, StrKey::Layers, StrKey::AddLayer,
        StrKey::DuplicateLayer, StrKey::DeleteLayer, StrKey::MoveLayerUp, StrKey::MoveLayerDown,
        StrKey::MergeDown, StrKey::FlattenAll, StrKey::BackgroundLayer, StrKey::NewLayerName,
        StrKey::Opacity, StrKey::BlendMode, StrKey::BlendNormal, StrKey::BlendMultiply,
        StrKey::BlendScreen, StrKey::BlendOverlay, StrKey::BlendDarken, StrKey::BlendLighten,
        StrKey::ToolMove,
        StrKey::ToolSelectRect, StrKey::ToolSelectLasso, StrKey::ToolMagicWand, StrKey::ToolBrush,
        StrKey::ToolEraser, StrKey::ToolFill, StrKey::ToolGradient, StrKey::ToolText,
        StrKey::ToolShape, StrKey::ToolEyedropper, StrKey::ToolStepStamp, StrKey::ToolBlurBrush,
        StrKey::ToolCrop, StrKey::ToolZoom, StrKey::BrushPencil, StrKey::BrushSoft,
        StrKey::BrushCalligraphy1, StrKey::BrushCalligraphy2, StrKey::BrushAirbrush,
        StrKey::BrushOil, StrKey::BrushCrayon, StrKey::BrushMarker, StrKey::BrushWatercolor,
        StrKey::BrushHighlighter, StrKey::Size, StrKey::Hardness, StrKey::Tolerance,
        StrKey::TransparentSelection, StrKey::Outline, StrKey::OutlineNone, StrKey::OutlineSolid,
        StrKey::OutlineDashed, StrKey::OutlineDotted, StrKey::FillStyle, StrKey::FillNone,
        StrKey::FillSolid, StrKey::GradientLinear, StrKey::GradientRadial, StrKey::Color1,
        StrKey::Color2, StrKey::SwapColors, StrKey::ResizeAndSkew, StrKey::WidthPx,
        StrKey::HeightPx, StrKey::KeepAspect, StrKey::SkewH, StrKey::SkewV, StrKey::Apply,
        StrKey::Cancel, StrKey::Crop, StrKey::RotateCW, StrKey::RotateCCW, StrKey::Rotate180,
        StrKey::FlipH, StrKey::FlipV, StrKey::RemoveBackground, StrKey::AdjustColors,
        StrKey::Brightness, StrKey::Contrast, StrKey::Saturation, StrKey::Hue, StrKey::Filters,
        StrKey::GaussianBlur, StrKey::Sharpen, StrKey::InvertColors, StrKey::Grayscale,
        StrKey::Sepia, StrKey::View, StrKey::ShowRulers, StrKey::ShowGrid, StrKey::FitWindow,
        StrKey::ResetZoom, StrKey::TextPlaceholder, StrKey::TextApply, StrKey::TextOpaqueBg,
        StrKey::Bold, StrKey::Italic, StrKey::Underline, StrKey::ShapeLine, StrKey::ShapeCurve,
        StrKey::ShapeRect, StrKey::ShapeRoundedRect, StrKey::ShapeEllipse, StrKey::ShapeTriangle,
        StrKey::ShapeRightTriangle, StrKey::ShapeDiamond, StrKey::ShapePentagon,
        StrKey::ShapeHexagon, StrKey::ShapeArrowRight, StrKey::ShapeArrowLeft,
        StrKey::ShapeArrowUp, StrKey::ShapeArrowDown, StrKey::ShapeStar4, StrKey::ShapeStar5,
        StrKey::ShapeStar6, StrKey::ShapeCalloutRect, StrKey::ShapeCalloutOval, StrKey::ShapeHeart,
        StrKey::ShapeLightning, StrKey::ShapePolygon, StrKey::ResetCounter, StrKey::About,
        StrKey::AboutSummary, StrKey::TransparentBg, StrKey::WhiteBg, StrKey::CommitShape,
        StrKey::SavedOk, StrKey::ErrorTitle, StrKey::UnsavedTitle, StrKey::UnsavedBody,
        StrKey::Discard,
        StrKey::NewTab, StrKey::OriginalProtectedTitle, StrKey::OriginalProtectedBody,
        StrKey::AddNewLayerAbove, StrKey::UnlockOriginal, StrKey::LayerMask, StrKey::AddMask,
        StrKey::AddMaskFromSelection, StrKey::InvertMask, StrKey::DeleteMask,
        StrKey::EditingMaskHint, StrKey::AddAdjustmentLayer, StrKey::LightingAndColor,
        StrKey::Exposure, StrKey::Warmth, StrKey::Shadows, StrKey::Highlights, StrKey::Vignette,
        StrKey::LayerEffects, StrKey::DropShadow, StrKey::OuterGlow, StrKey::OuterStroke,
        StrKey::SelectionActive, StrKey::CopyToNewLayer, StrKey::BlurGaussian, StrKey::BlurPixelate,
        StrKey::BlurSmudge, StrKey::Strength, StrKey::ShapeOutlineOnly, StrKey::ShapeFillOnly,
        StrKey::ShapeBoth, StrKey::ApplyCrop, StrKey::CropFree, StrKey::CropSquare,
        StrKey::AiBgTitle, StrKey::AiBgDesc, StrKey::AiModelFast, StrKey::AiModelPro,
        StrKey::AiInstantMode, StrKey::AiDownloadAndRun, StrKey::AiDownloading,
        StrKey::AiProcessing, StrKey::AiDoneMask,
        StrKey::ToolSmartSelect, StrKey::ToolMagicEraser, StrKey::AiStudioMenu,
        StrKey::AiMagicEraseApply, StrKey::AiMagicEraseClear, StrKey::AiMagicEraseHint,
        StrKey::AiMagicEraseDone, StrKey::AiUpscaleTitle, StrKey::AiUpscaleDesc,
        StrKey::AiUpscale2x, StrKey::AiUpscale4x, StrKey::AiUpscaleDone,
        StrKey::AiBokehTitle, StrKey::AiBokehDesc, StrKey::AiFocusDepth,
        StrKey::AiFocusRange, StrKey::AiBlurIntensity, StrKey::AiBokehDone,
        StrKey::AiSmartSelectHint, StrKey::AiSmartSelectDone, StrKey::AiComputingDepth,
        StrKey::AiEncodingImage,
        StrKey::MenuFile, StrKey::MenuEdit, StrKey::MenuImage, StrKey::MenuLayer,
        StrKey::MenuFilters, StrKey::SaveProject, StrKey::ExportImage, StrKey::ExportFormat,
        StrKey::ExportQuality, StrKey::ExportScale, StrKey::EstimatedSize,
        StrKey::EditableProjectOra, StrKey::TransformLayer, StrKey::ScalePercent,
        StrKey::RotationDeg,
        StrKey::CloseTab, StrKey::MenuAi, StrKey::Print, StrKey::PrintLayoutTab,
        StrKey::PrintScaleMode, StrKey::PrintFitPage, StrKey::PrintFillPage,
        StrKey::PrintOriginalSize, StrKey::PrintCenterPage, StrKey::PrintDone,
        StrKey::PdfDocument, StrKey::SvgDocument,
        StrKey::ConfirmDeleteLayerTitle, StrKey::ConfirmDeleteLayerBody,
        StrKey::TextLayerPrefix,
        StrKey::MenuSelect, StrKey::InspectorAi, StrKey::ResetAll, StrKey::LayerOpacity, StrKey::LayerTagAdj, StrKey::LayerTagMask, StrKey::LayerTagLocked, StrKey::MoreOptions, StrKey::AiLocalNote, StrKey::AiStart, StrKey::AiRun, StrKey::AiAdjust, StrKey::AiUpscaleVerb, StrKey::RenameLayer, StrKey::BlendDisabledAdjHint, StrKey::FxDisabledAdjHint, StrKey::FormatNotePng, StrKey::FormatNoteJpg, StrKey::FormatNoteWebp, StrKey::FormatNoteOra, StrKey::FormatNoteSvg, StrKey::FormatNotePdf, StrKey::ZoomHint, StrKey::EyedropperHint,
    ];
}

/// Complete 18-language translation table.
pub fn tr_lang(lang: Lang, key: StrKey) -> &'static str {
    let idx = lang as usize;
    let table: [&'static str; 18] = match key {
        // Order: en, ar, fr, es, de, tr, ru, pt, it, zh, hi, ur, ms, id, fa, ps, uz, tk
        StrKey::AppTitle => [
            "Sadeem Image Editor", "محرر صور سديم", "Éditeur d'images Sadeem", "Editor de imágenes Sadeem", "Sadeem Bildeditor", "Sadeem Görüntü Düzenleyici",
            "Редактор изображений Sadeem", "Editor de Imagens Sadeem", "Editor di immagini Sadeem", "Sadeem 图像编辑器", "सदीम छवि संपादक", "سدیم تصویری ایڈیٹر",
            "Penyunting Imej Sadeem", "Editor Gambar Sadeem", "ویرایشگر تصویر سدیم", "د سدیم انځور سموونکی", "Sadeem Rasm Muharriri", "Sadeem Surat Redaktory",
        ],
        StrKey::Untitled => [
            "Untitled", "بدون عنوان", "Sans titre", "Sin título", "Unbenannt", "Adsız",
            "Без названия", "Sem título", "Senza titolo", "未命名", "बिना शीर्षक", "بلا عنوان",
            "Tanpa Tajuk", "Tanpa Judul", "بدون عنوان", "بې سرلیکه", "Nomsiz", "Atsyz",
        ],
        StrKey::NewCanvas => [
            "New Canvas", "لوحة جديدة", "Nouveau canevas", "Nuevo lienzo", "Neue Leinwand", "Yeni Tuval",
            "Новый холст", "Nova tela", "Nuova tela", "新建画布", "नया कैनवास", "نیا کینوس",
            "Kanvas Baharu", "Kanvas Baru", "بوم جدید", "نوی کینوس", "Yangi mato", "Täze tuwal",
        ],
        StrKey::Open => [
            "Open", "فتح", "Ouvrir", "Abrir", "Öffnen", "Aç",
            "Открыть", "Abrir", "Apri", "打开", "खोलें", "کھولیں",
            "Buka", "Buka", "باز کردن", "پرانیستل", "Ochish", "Açmak",
        ],
        StrKey::Save => [
            "Save", "حفظ", "Enregistrer", "Guardar", "Speichern", "Kaydet",
            "Сохранить", "Salvar", "Salva", "保存", "सहेजें", "محفوظ کریں",
            "Simpan", "Simpan", "ذخیره", "خوندي کول", "Saqlash", "Ýatda sakla",
        ],
        StrKey::SaveAs => [
            "Save As…", "حفظ باسم…", "Enregistrer sous…", "Guardar como…", "Speichern unter…", "Farklı Kaydet…",
            "Сохранить как…", "Salvar como…", "Salva con nome…", "另存为…", "इस रूप में सहेजें…", "بطور محفوظ کریں…",
            "Simpan Sebagai…", "Simpan Sebagai…", "ذخیره با نام…", "په بل نوم خوندي کول…", "Boshqacha saqlash…", "Başgaça ýatda sakla…",
        ],
        StrKey::Export => [
            "Export Image", "تصدير صورة", "Exporter l'image", "Exportar imagen", "Bild exportieren", "Resmi Dışa Aktar",
            "Экспорт изображения", "Exportar imagem", "Esporta immagine", "导出图像", "छवि निर्यात करें", "تصویر برآمد کریں",
            "Eksport Imej", "Ekspor Gambar", "خروجی تصویر", "انځور صادرول", "Rasmni eksport qilish", "Suraty eksport et",
        ],
        StrKey::ImportLayer => [
            "Import Image as Layer", "إدراج صورة كطبقة", "Importer en calque", "Importar como capa", "Als Ebene importieren", "Katman Olarak İçe Aktar",
            "Импорт как слой", "Importar como camada", "Importa come livello", "导入为图层", "परत के रूप में आयात करें", "تصویر کو پرت کے طور پر لائیں",
            "Import sebagai Lapisan", "Impor sebagai Lapisan", "ورود تصویر به عنوان لایه", "انځور د طبقې په توګه راوړل", "Qatlam sifatida kiritish", "Gatlak hökmünde getir",
        ],
        StrKey::Undo => [
            "Undo", "تراجع", "Annuler", "Deshacer", "Rückgängig", "Geri Al",
            "Отменить", "Desfazer", "Annulla", "撤销", "पूर्ववत करें", "واپس کریں",
            "Buat Asal", "Urungkan", "واگرد", "بېرته راګرځول", "Bekor qilish", "Yza al",
        ],
        StrKey::Redo => [
            "Redo", "إعادة", "Rétablir", "Rehacer", "Wiederholen", "Yinele",
            "Повторить", "Refazer", "Ripeti", "重做", "फिर से करें", "دوبارہ کریں",
            "Buat Semula", "Ulangi", "از نو", "بیا کول", "Qaytarish", "Gaýtala",
        ],
        StrKey::Cut => [
            "Cut", "قص", "Couper", "Cortar", "Ausschneiden", "Kes",
            "Вырезать", "Recortar", "Taglia", "剪切", "काटें", "کاٹیں",
            "Potong", "Potong", "برش", "پرې کول", "Kesish", "Kes",
        ],
        StrKey::Copy => [
            "Copy", "نسخ", "Copier", "Copiar", "Kopieren", "Kopyala",
            "Копировать", "Copiar", "Copia", "复制", "कॉपी करें", "کاپی کریں",
            "Salin", "Salin", "کپی", "کاپي کول", "Nusxalash", "Göçür",
        ],
        StrKey::Paste => [
            "Paste", "لصق", "Coller", "Pegar", "Einfügen", "Yapıştır",
            "Вставить", "Colar", "Incolla", "粘贴", "पेस्ट करें", "چسپاں کریں",
            "Tampal", "Tempel", "چسباندن", "لګول", "Joylashtirish", "Goý",
        ],
        StrKey::Delete => [
            "Delete", "حذف", "Supprimer", "Eliminar", "Löschen", "Sil",
            "Удалить", "Excluir", "Elimina", "删除", "हटाएं", "حذف کریں",
            "Padam", "Hapus", "حذف", "ړنګول", "Oʻchirish", "Poz",
        ],
        StrKey::SelectAll => [
            "Select All", "تحديد الكل", "Tout sélectionner", "Seleccionar todo", "Alles auswählen", "Tümünü Seç",
            "Выделить всё", "Selecionar tudo", "Seleziona tutto", "全选", "सभी चुनें", "سب منتخب کریں",
            "Pilih Semua", "Pilih Semua", "انتخاب همه", "ټول ټاکل", "Barchasini tanlash", "Ählisini saýla",
        ],
        StrKey::InvertSelection => [
            "Invert Selection", "عكس التحديد", "Inverser la sélection", "Invertir selección", "Auswahl umkehren", "Seçimi Tersine Çevir",
            "Инвертировать выделение", "Inverter seleção", "Inverti selezione", "反选", "चयन उलटें", "انتخاب الٹ دیں",
            "Songsangkan Pilihan", "Balikkan Pilihan", "وارونه کردن انتخاب", "ټاکنه سرچپه کول", "Tanlovni teskari qilish", "Saýlamany ters öwür",
        ],
        StrKey::Deselect => [
            "Deselect", "إلغاء التحديد", "Désélectionner", "Deseleccionar", "Auswahl aufheben", "Seçimi Kaldır",
            "Снять выделение", "Desmarcar", "Deseleziona", "取消选择", "चयन हटाएं", "انتخاب ختم کریں",
            "Nyahpilih", "Hapus Pilihan", "لغو انتخاب", "ټاکنه لغوه کول", "Tanlovni bekor qilish", "Saýlamany aýyr",
        ],
        StrKey::Layers => [
            "Layers", "الطبقات", "Calques", "Capas", "Ebenen", "Katmanlar",
            "Слои", "Camadas", "Livelli", "图层", "परतें", "پرتیں",
            "Lapisan", "Lapisan", "لایه‌ها", "طبقې", "Qatlamlar", "Gatlaklar",
        ],
        StrKey::AddLayer => [
            "Add Layer", "إضافة طبقة", "Ajouter un calque", "Añadir capa", "Ebene hinzufügen", "Katman Ekle",
            "Добавить слой", "Adicionar camada", "Aggiungi livello", "添加图层", "परत जोड़ें", "پرت شامل کریں",
            "Tambah Lapisan", "Tambah Lapisan", "افزودن لایه", "طبقه زیاتول", "Qatlam qoʻshish", "Gatlak goş",
        ],
        StrKey::DuplicateLayer => [
            "Duplicate Layer", "تكرار الطبقة", "Dupliquer le calque", "Duplicar capa", "Ebene duplizieren", "Katmanı Çoğalt",
            "Дублировать слой", "Duplicar camada", "Duplica livello", "复制图层", "परत की प्रतिलिपि बनाएं", "پرت کی نقل بنائیں",
            "Duplikasi Lapisan", "Duplikat Lapisan", "تکثیر لایه", "طبقه دوه چنده کول", "Qatlamni nusxalash", "Gatlaga nusga al",
        ],
        StrKey::DeleteLayer => [
            "Delete Layer", "حذف الطبقة", "Supprimer le calque", "Eliminar capa", "Ebene löschen", "Katmanı Sil",
            "Удалить слой", "Excluir camada", "Elimina livello", "删除图层", "परत हटाएं", "پرت حذف کریں",
            "Padam Lapisan", "Hapus Lapisan", "حذف لایه", "طبقه ړنګول", "Qatlamni oʻchirish", "Gatlaga poz",
        ],
        StrKey::MoveLayerUp => [
            "Move Up", "تحريك لأعلى", "Monter", "Subir", "Nach oben", "Yukarı Taşı",
            "Поднять", "Mover para cima", "Sposta su", "上移", "ऊपर ले जाएं", "اوپر لے جائیں",
            "Naikkan", "Naikkan", "انتقال به بالا", "پورته وړل", "Yuqoriga", "Ýokary geçir",
        ],
        StrKey::MoveLayerDown => [
            "Move Down", "تحريك لأسفل", "Descendre", "Bajar", "Nach unten", "Aşağı Taşı",
            "Опустить", "Mover para baixo", "Sposta giù", "下移", "नीचे ले जाएं", "نیچے لے جائیں",
            "Turunkan", "Turunkan", "انتقال به پایین", "ښکته وړل", "Pastga", "Aşak geçir",
        ],
        StrKey::MergeDown => [
            "Merge Down", "دمج للأسفل", "Fusionner vers le bas", "Combinar hacia abajo", "Nach unten vereinen", "Aşağı Birleştir",
            "Объединить вниз", "Mesclar para baixo", "Unisci sotto", "向下合并", "नीचे मिलाएं", "نیچے ضم کریں",
            "Cantum ke Bawah", "Gabung ke Bawah", "ادغام با لایه پایین", "لاندې سره یوځای کول", "Pastki bilan birlashtirish", "Aşak birleşdir",
        ],
        StrKey::FlattenAll => [
            "Flatten Image", "تسطيح جميع الطبقات", "Aplatir l'image", "Acoplar imagen", "Bild zusammenfügen", "Görüntüyü Düzleştir",
            "Свести слои", "Achatar imagem", "Unisci tutti i livelli", "拼合图像", "छवि समतल करें", "تمام پرتیں یکجا کریں",
            "Ratakan Imej", "Ratakan Gambar", "تخت کردن تصویر", "ټولې طبقې یو کول", "Qatlamlarni birlashtirish", "Ähli gatlaklary birleşdir",
        ],
        StrKey::BackgroundLayer => [
            "Background", "الخلفية", "Arrière-plan", "Fondo", "Hintergrund", "Arka Plan",
            "Фон", "Fundo", "Sfondo", "背景", "पृष्ठभूमि", "پس منظر",
            "Latar Belakang", "Latar Belakang", "پس‌زمینه", "شالید", "Fon", "Arka fon",
        ],
        StrKey::NewLayerName => [
            "Layer", "طبقة", "Calque", "Capa", "Ebene", "Katman",
            "Слой", "Camada", "Livello", "图层", "परत", "پرت",
            "Lapisan", "Lapisan", "لایه", "طبقه", "Qatlam", "Gatlak",
        ],
        StrKey::Opacity => [
            "Opacity", "الشفافية", "Opacité", "Opacidad", "Deckkraft", "Opaklık",
            "Непрозрачность", "Opacidade", "Opacità", "不透明度", "अपारदर्शिता", "شفافیت",
            "Kelegapan", "Opasitas", "شفافیت", "روڼوالی", "Shaffoflik", "Durylyk",
        ],
        StrKey::BlendMode => [
            "Blend", "المزج", "Fusion", "Fusión", "Modus", "Karışım",
            "Режим", "Mesclagem", "Fusione", "混合模式", "मिश्रण", "امتزاج",
            "Adunan", "Mode Padu", "ترکیب", "ګډول", "Aralashtirish", "Garyşdyrmak",
        ],
        StrKey::BlendNormal => [
            "Normal", "عادي", "Normal", "Normal", "Normal", "Normal",
            "Обычный", "Normal", "Normale", "正常", "सामान्य", "عام",
            "Normal", "Normal", "عادی", "عادي", "Oddiy", "Adaty",
        ],
        StrKey::BlendMultiply => [
            "Multiply", "ضرب", "Produit", "Multiplicar", "Multiplizieren", "Çarpma",
            "Умножение", "Multiplicação", "Moltiplica", "正片叠底", "गुणा", "ضرب",
            "Darab", "Kalikan", "ضرب", "ضرب", "Koʻpaytirish", "Köpeltmek",
        ],
        StrKey::BlendScreen => [
            "Screen", "شاشة", "Écran", "Trama", "Negativ multiplizieren", "Ekran",
            "Экран", "Tela", "Scolora", "滤色", "स्क्रीन", "اسکرین",
            "Skrin", "Layar", "صفحه", "سکرین", "Ekran", "Ekran",
        ],
        StrKey::BlendOverlay => [
            "Overlay", "تراكب", "Incrustation", "Superponer", "Überlagern", "Kaplama",
            "Перекрытие", "Sobrepor", "Sovrapponi", "叠加", "ओवरले", "اوورلے",
            "Tindihan", "Tumpuk", "روکش", "پوښل", "Qoplash", "Üstüne goýmak",
        ],
        StrKey::BlendDarken => [
            "Darken", "تغميق", "Obscurcir", "Oscurecer", "Abdunkeln", "Koyulaştır",
            "Затемнение", "Escurecer", "Scurisci", "变暗", "गहरा करें", "گہرا کریں",
            "Gelapkan", "Gelapkan", "تیره کردن", "تیاره کول", "Qoraytirish", "Garaňkylat",
        ],
        StrKey::BlendLighten => [
            "Lighten", "تفتيح", "Éclaircir", "Aclarar", "Aufhellen", "Aydınlat",
            "Осветление", "Clarear", "Schiarisci", "变亮", "हल्का करें", "ہلکا کریں",
            "Cerahkan", "Cerahkan", "روشن کردن", "روښانه کول", "Yoritish", "Ýagtylt",
        ],
        StrKey::ToolMove => [
            "Move (V)", "التحريك (V)", "Déplacer (V)", "Mover (V)", "Verschieben (V)", "Taşı (V)",
            "Перемещение (V)", "Mover (V)", "Sposta (V)", "移动 (V)", "मूव करें (V)", "منتقل کریں (V)",
            "Alih (V)", "Pindah (V)", "جابه‌جایی (V)", "حرکت ورکول (V)", "Koʻchirish (V)", "Süýşürmek (V)",
        ],
        StrKey::ToolSelectRect => [
            "Rectangle Select", "تحديد مستطيل", "Sélection rectangulaire", "Selección rectangular", "Rechteck-Auswahl", "Dikdörtgen Seçim",
            "Прямоугольное выделение", "Seleção retangular", "Selezione rettangolare", "矩形选择", "आयत चयन", "مستطیل انتخاب",
            "Pilih Segi Empat", "Pilih Persegi", "انتخاب مستطیلی", "مستطیل ټاکنه", "Toʻrtburchak tanlov", "Gönüburçly saýlama",
        ],
        StrKey::ToolSelectLasso => [
            "Free-form Select", "تحديد حر", "Sélection libre", "Selección libre", "Freiform-Auswahl", "Serbest Seçim",
            "Свободное выделение", "Seleção livre", "Selezione a mano libera", "自由选择", "मुक्त चयन", "آزاد انتخاب",
            "Pilih Bebas", "Pilih Bebas", "انتخاب آزاد", "آزاد ټاکنه", "Erkin tanlov", "Erkin saýlama",
        ],
        StrKey::ToolMagicWand => [
            "Magic Wand", "العصا السحرية", "Baguette magique", "Varita mágica", "Zauberstab", "Sihirli Değnek",
            "Волшебная палочка", "Varinha mágica", "Bacchetta magica", "魔棒工具", "जादुई छड़ी", "جادوئی چھڑی",
            "Tongkat Ajaib", "Tongkat Ajaib", "عصای جادویی", "جادويي لکړه", "Sehrli tayoqcha", "Jadyly taýak",
        ],
        StrKey::ToolBrush => [
            "Brushes", "الفرش", "Pinceaux", "Pinceles", "Pinsel", "Fırçalar",
            "Кисти", "Pincéis", "Pennelli", "画笔", "ब्रश", "برش",
            "Berus", "Kuas", "قلم‌موها", "برسونه", "Moʻyqalamlar", "Çotgalar",
        ],
        StrKey::ToolEraser => [
            "Eraser", "ممحاة", "Gomme", "Borrador", "Radiergummi", "Silgi",
            "Ластик", "Borracha", "Gomma", "橡皮擦", "रबड़", "ربڑ",
            "Pemadam", "Penghapus", "پاک‌کن", "پاکوونکی", "Oʻchirgʻich", "Bozguç",
        ],
        StrKey::ToolFill => [
            "Fill Bucket", "دلو التعبئة", "Pot de peinture", "Relleno", "Füllwerkzeug", "Doldurma",
            "Заливка", "Preenchimento", "Riempimento", "油漆桶", "रंग भरें", "رنگ بھریں",
            "Isian Warna", "Cat Tuang", "سطل رنگ", "رنګ ډکول", "Boʻyoq quyish", "Reňk doldurmak",
        ],
        StrKey::ToolGradient => [
            "Gradient", "تدرج لوني", "Dégradé", "Degradado", "Farbverlauf", "Gradyan",
            "Градиент", "Gradiente", "Sfumatura", "渐变", "ग्रेडिएंट", "گریڈینٹ",
            "Gradien", "Gradien", "گرادیان", "تدریجي رنګ", "Gradiyent", "Gradiýent",
        ],
        StrKey::ToolText => [
            "Text", "نص", "Texte", "Texto", "Text", "Metin",
            "Текст", "Texto", "Testo", "文本", "पाठ", "متن",
            "Teks", "Teks", "متن", "متن", "Matn", "Tekst",
        ],
        StrKey::ToolShape => [
            "Shapes", "الأشكال", "Formes", "Formas", "Formen", "Şekiller",
            "Фигуры", "Formas", "Forme", "形状", "आकृतियाँ", "اشکال",
            "Bentuk", "Bentuk", "شکل‌ها", "بڼې", "Shakllar", "Şekiller",
        ],
        StrKey::ToolEyedropper => [
            "Color Picker", "القطارة", "Pipette", "Cuentagotas", "Pipette", "Renk Seçici",
            "Пипетка", "Conta-gotas", "Contagocce", "取色器", "रंग पिकर", "رنگ چنندہ",
            "Pemilih Warna", "Pipet Warna", "قطره‌چکان", "رنګ اخیستونکی", "Rang tanlagich", "Reňk damjasy",
        ],
        StrKey::ToolStepStamp => [
            "Step Numbers", "أرقام الخطوات", "Numéros d'étape", "Números de paso", "Schrittnummern", "Adım Numaraları",
            "Нумерация шагов", "Números de passo", "Numeri passo", "步骤编号", "चरण संख्या", "مرحلہ نمبر",
            "Nombor Langkah", "Nomor Langkah", "شماره مراحل", "د پړاوونو شمېرې", "Qadam raqamlari", "Ädim belgileri",
        ],
        StrKey::ToolBlurBrush => [
            "Blur / Pixelate Brush", "فرشاة التعتيم والتمويه", "Pinceau flou / pixelliser", "Pincel desenfoque / pixelar", "Weichzeichner / Verpixeln", "Bulanıklaştır / Pikselleştir",
            "Кисть размытия / пикселизации", "Pincel desfoque / pixelizar", "Pennello sfoca / pixel", "马赛克/模糊画笔", "धुंधला / पिक्सेलेट ब्रश", "دھندلا / پکسل برش",
            "Berus Kabur / Piksel", "Kuas Buram / Piksel", "قلم‌مو محو / پیکسلی", "تت او پکسل برس", "Xiralashtirish moʻyqalami", "Bulaşyk çotga",
        ],
        StrKey::ToolCrop => [
            "Crop", "قص", "Recadrer", "Recortar", "Zuschneiden", "Kırp",
            "Обрезать", "Cortar", "Ritaglia", "裁剪", "क्रॉप करें", "کاٹیں",
            "Pangkas", "Pangkas", "برش کادر", "پرې کول", "Qirqish", "Kesmek",
        ],
        StrKey::ToolZoom => [
            "Magnifier", "التكبير", "Loupe", "Lupa", "Lupe", "Büyüteç",
            "Лупа", "Lupa", "Lente", "放大镜", "आवर्धक", "بڑا دیکھیں",
            "Kanta Pembesar", "Kaca Pembesar", "ذره‌بین", "ذره بین", "Lupa", "Ulaldyjy",
        ],
        StrKey::BrushPencil => [
            "Pencil", "قلم رصاص", "Crayon", "Lápiz", "Bleistift", "Kurşun Kalem",
            "Карандаш", "Lápis", "Matita", "铅笔", "पेंसिल", "پنسل",
            "Pensel", "Pensil", "مداد", "پنسل", "Qalam", "Galam",
        ],
        StrKey::BrushSoft => [
            "Brush", "فرشاة ناعمة", "Pinceau", "Pincel", "Pinsel", "Fırça",
            "Кисть", "Pincel", "Pennello", "画笔", "ब्रश", "برش",
            "Berus", "Kuas", "قلم‌مو", "برس", "Moʻyqalam", "Çotga",
        ],
        StrKey::BrushCalligraphy1 => [
            "Calligraphy 1", "خط عربي ١", "Calligraphie 1", "Caligrafía 1", "Kalligrafie 1", "Kaligrafi 1",
            "Каллиграфия 1", "Caligrafia 1", "Calligrafia 1", "书法笔 1", "सुलेख 1", "خطاطی 1",
            "Kaligrafi 1", "Kaligrafi 1", "خوشنویسی ۱", "خطاطي ۱", "Xattotlik 1", "Kalligrafiýa 1",
        ],
        StrKey::BrushCalligraphy2 => [
            "Calligraphy 2", "خط عربي ٢", "Calligraphie 2", "Caligrafía 2", "Kalligrafie 2", "Kaligrafi 2",
            "Каллиграфия 2", "Caligrafia 2", "Calligrafia 2", "书法笔 2", "सुलेख 2", "خطاطی 2",
            "Kaligrafi 2", "Kaligrafi 2", "خوشنویسی ۲", "خطاطي ۲", "Xattotlik 2", "Kalligrafiýa 2",
        ],
        StrKey::BrushAirbrush => [
            "Airbrush", "بخاخ هوائي", "Aérographe", "Aerógrafo", "Airbrush", "Püskürtme",
            "Аэрограф", "Aerógrafo", "Aerografo", "喷枪", "एयरब्रश", "ایئر برش",
            "Semburan", "Kuas Semprot", "ایربراش", "سپری برس", "Purkagich", "Pürküji",
        ],
        StrKey::BrushOil => [
            "Oil Brush", "فرشاة زيتية", "Pinceau huile", "Pincel óleo", "Ölpinsel", "Yağlı Boya",
            "Масляная кисть", "Pincel a óleo", "Pennello olio", "油画笔", "ऑयल ब्रश", "آئل برش",
            "Berus Minyak", "Kuas Cat Minyak", "قلم‌مو رنگ روغن", "غوړین برس", "Moyli moʻyqalam", "Ýagly çotga",
        ],
        StrKey::BrushCrayon => [
            "Crayon", "قلم شمعي", "Pastel", "Crayón", "Wachsmalstift", "Pastel Boya",
            "Мелок", "Giz de cera", "Pastello", "蜡笔", "क्रेयॉन", "مومی رنگ",
            "Krayon", "Krayon", "مداد شمعی", "مومي رنګ", "Boʻr qalam", "Mum galam",
        ],
        StrKey::BrushMarker => [
            "Marker", "قلم ماركر", "Marqueur", "Marcador", "Marker", "Keçeli Kalem",
            "Маркер", "Marcador", "Pennarello", "记号笔", "मार्कर", "مارکر",
            "Penanda", "Spidol", "ماژیک", "مارکر", "Marker", "Marker",
        ],
        StrKey::BrushWatercolor => [
            "Watercolor", "ألوان مائية", "Aquarelle", "Acuarela", "Aquarell", "Sulu Boya",
            "Акварель", "Aquarela", "Acquerello", "水彩笔", "वॉटरकलर", "آبی رنگ",
            "Cat Air", "Cat Air", "آبرنگ", "اوبو رنګ", "Akvarel", "Akwarel",
        ],
        StrKey::BrushHighlighter => [
            "Highlighter", "قلم تظليل", "Surligneur", "Resaltador", "Textmarker", "Fosforlu Kalem",
            "Маркер-выделитель", "Marca-texto", "Evidenziatore", "荧光笔", "हाइलाइटर", "ہائی لائٹر",
            "Penyerlah", "Stabilo", "هایلایتر", "نښه کوونکی", "Ajratgich", "Belleýji",
        ],
        StrKey::Size => [
            "Size", "الحجم", "Taille", "Tamaño", "Größe", "Boyut",
            "Размер", "Tamanho", "Dimensione", "大小", "आकार", "سائز",
            "Saiz", "Ukuran", "اندازه", "کچه", "Oʻlcham", "Ölçeg",
        ],
        StrKey::Hardness => [
            "Hardness", "الصلابة", "Dureté", "Dureza", "Härte", "Sertlik",
            "Жёсткость", "Dureza", "Durezza", "硬度", "कठोरता", "سختی",
            "Kekerasan", "Kekerasan", "سختی", "سختوالی", "Qattiqlik", "Gatylyk",
        ],
        StrKey::Tolerance => [
            "Tolerance", "الحساسية", "Tolérance", "Tolerancia", "Toleranz", "Tolerans",
            "Допуск", "Tolerância", "Tolleranza", "容差", "सहिष्णुता", "حساسیت",
            "Toleransi", "Toleransi", "تلرانس", "حساسیت", "Sezgirlik", "Duýgurlyk",
        ],
        StrKey::TransparentSelection => [
            "Transparent selection", "تحديد شفاف", "Sélection transparente", "Selección transparente", "Transparente Auswahl", "Saydam seçim",
            "Прозрачное выделение", "Seleção transparente", "Selezione trasparente", "透明选择", "पारदर्शी चयन", "شفاف انتخاب",
            "Pilihan lutsinar", "Pilihan transparan", "انتخاب شفاف", "رڼه ټاکنه", "Shaffof tanlov", "Dury saýlama",
        ],
        StrKey::Outline => [
            "Outline", "الحد", "Contour", "Contorno", "Kontur", "Anahat",
            "Контур", "Contorno", "Contorno", "轮廓", "बाहरी रेखा", "بیرونی خط",
            "Garis Luar", "Garis Tepi", "خط دور", "بهرنۍ کرښه", "Chiziq", "Çyzgy",
        ],
        StrKey::OutlineNone => [
            "No outline", "بدون حد", "Sans contour", "Sin contorno", "Keine Kontur", "Anahat yok",
            "Без контура", "Sem contorno", "Nessun contorno", "无轮廓", "कोई रूपरेखा नहीं", "بغیر خط",
            "Tiada garis luar", "Tanpa garis", "بدون خط", "بې کرښې", "Chiziqsiz", "Çyzgysyz",
        ],
        StrKey::OutlineSolid => [
            "Solid", "متصل", "Plein", "Sólido", "Durchgezogen", "Düz",
            "Сплошной", "Sólido", "Continuo", "实线", "ठोस", "مکمل",
            "Padu", "Padat", "توپر", "بشپړ", "Yaxlit", "Doly",
        ],
        StrKey::OutlineDashed => [
            "Dashed", "متقطع", "Tirets", "Guiones", "Gestrichelt", "Kesikli",
            "Пунктир", "Tracejado", "Tratteggiato", "虚线", "डैश्ड", "ڈیش",
            "Sengkang", "Putus-putus", "خط‌چین", "ماته کرښه", "Uzuk chiziq", "Üzük çyzyk",
        ],
        StrKey::OutlineDotted => [
            "Dotted", "منقّط", "Pointillés", "Punteado", "Gepunktet", "Noktalı",
            "Точки", "Pontilhado", "Punteggiato", "点线", "बिंदुदार", "نقطے دار",
            "Bertitik", "Titik-titik", "نقطه‌چین", "ټکی شوې", "Nuqtali", "Nokatly",
        ],
        StrKey::FillStyle => [
            "Fill", "التعبئة", "Remplissage", "Relleno", "Füllung", "Dolgu",
            "Заливка", "Preenchimento", "Riempimento", "填充", "भराव", "بھرائی",
            "Isian", "Isian", "پر کردن", "ډکول", "Toʻldirish", "Doldurmak",
        ],
        StrKey::FillNone => [
            "No fill", "بدون تعبئة", "Sans remplissage", "Sin relleno", "Keine Füllung", "Dolgu yok",
            "Без заливки", "Sem preenchimento", "Nessun riempimento", "无填充", "कोई भराव नहीं", "بغیر بھرائی",
            "Tiada isian", "Tanpa isian", "بدون رنگ", "بې ډکولو", "Toʻldirishsiz", "Doldurmasyz",
        ],
        StrKey::FillSolid => [
            "Solid fill", "تعبئة مصمتة", "Remplissage uni", "Relleno sólido", "Einfarbig", "Düz dolgu",
            "Сплошная заливка", "Preenchimento sólido", "Colore pieno", "纯色填充", "ठोस भराव", "مکمل رنگ",
            "Isian padu", "Isian padat", "پر کردن کامل", "بشپړ ډکول", "Yaxlit toʻldirish", "Doly doldurma",
        ],
        StrKey::GradientLinear => [
            "Linear", "خطي", "Linéaire", "Lineal", "Linear", "Doğrusal",
            "Линейный", "Linear", "Lineare", "线性", "रैखिक", "لکیری",
            "Linear", "Linier", "خطی", "خطي", "Chiziqli", "Çyzykly",
        ],
        StrKey::GradientRadial => [
            "Radial", "دائري", "Radial", "Radial", "Radial", "Dairesel",
            "Радиальный", "Radial", "Radiale", "径向", "रेडियल", "دائروی",
            "Jejari", "Radial", "شعاعی", "دایروي", "Radial", "Tegelek",
        ],
        StrKey::Color1 => [
            "Color 1 (Primary)", "اللون ١ (الأساسي)", "Couleur 1", "Color 1", "Farbe 1", "Renk 1",
            "Цвет 1", "Cor 1", "Colore 1", "颜色 1", "रंग 1", "رنگ 1",
            "Warna 1", "Warna 1", "رنگ ۱", "رنګ ۱", "Rang 1", "Reňk 1",
        ],
        StrKey::Color2 => [
            "Color 2 (Secondary)", "اللون ٢ (الثانوي)", "Couleur 2", "Color 2", "Farbe 2", "Renk 2",
            "Цвет 2", "Cor 2", "Colore 2", "颜色 2", "रंग 2", "رنگ 2",
            "Warna 2", "Warna 2", "رنگ ۲", "رنګ ۲", "Rang 2", "Reňk 2",
        ],
        StrKey::SwapColors => [
            "Swap Colors (X)", "تبديل اللونين (X)", "Inverser les couleurs (X)", "Intercambiar colores (X)", "Farben tauschen (X)", "Renkleri Değiştir (X)",
            "Поменять цвета (X)", "Trocar cores (X)", "Scambia colori (X)", "切换颜色 (X)", "रंग बदलें (X)", "رنگ بدلیں (X)",
            "Tukar Warna (X)", "Tukar Warna (X)", "جابه‌جایی رنگ‌ها (X)", "رنګونه بدلول (X)", "Ranglarni almashtirish (X)", "Reňkleri çalyş (X)",
        ],
        StrKey::ResizeAndSkew => [
            "Resize & Skew", "تغيير الحجم والإمالة", "Redimensionner et incliner", "Cambiar tamaño y sesgar", "Größe ändern & Neigen", "Yeniden Boyutlandır ve Eğ",
            "Изменить размер и наклон", "Redimensionar e inclinar", "Ridimensiona e inclina", "调整大小和扭曲", "आकार बदलें और तिरछा करें", "سائز اور جھکاؤ بدلیں",
            "Ubah Saiz & Condong", "Ubah Ukuran & Miringkan", "تغییر اندازه و کج کردن", "کچه بدلول او کوږول", "Oʻlcham va qiyalik", "Ölçeg we egmek",
        ],
        StrKey::WidthPx => [
            "Width (px)", "العرض (بكسل)", "Largeur (px)", "Ancho (px)", "Breite (px)", "Genişlik (px)",
            "Ширина (пикс)", "Largura (px)", "Larghezza (px)", "宽度 (像素)", "चौड़ाई (px)", "چوڑائی (px)",
            "Lebar (px)", "Lebar (px)", "عرض (پیکسل)", "عرض (px)", "Kenglik (px)", "Ini (px)",
        ],
        StrKey::HeightPx => [
            "Height (px)", "الارتفاع (بكسل)", "Hauteur (px)", "Alto (px)", "Höhe (px)", "Yükseklik (px)",
            "Высота (пикс)", "Altura (px)", "Altezza (px)", "高度 (像素)", "ऊंचाई (px)", "اونچائی (px)",
            "Tinggi (px)", "Tinggi (px)", "ارتفاع (پیکسل)", "لوړوالی (px)", "Balandlik (px)", "Boýy (px)",
        ],
        StrKey::KeepAspect => [
            "Maintain aspect ratio", "الحفاظ على نسبة الأبعاد", "Conserver les proportions", "Mantener relación de aspecto", "Seitenverhältnis beibehalten", "En-boy oranını koru",
            "Сохранять пропорции", "Manter proporção", "Mantieni proporzioni", "保持纵横比", "पहलू अनुपात बनाए रखें", "تناسب برقرار رکھیں",
            "Kekalkan nisbah aspek", "Pertahankan rasio aspek", "حفظ نسبت تصویر", "د اړخونو تناسب ساتل", "Nisbatni saqlash", "Nisbaty sakla",
        ],
        StrKey::SkewH => [
            "Horizontal skew (°)", "إمالة أفقية (°)", "Inclinaison H (°)", "Sesgo horizontal (°)", "Horiz. Neigung (°)", "Yatay eğim (°)",
            "Наклон по гориз. (°)", "Inclinação horiz. (°)", "Inclinazione O (°)", "水平扭曲 (°)", "क्षैतिज झुकाव (°)", "افقی جھکاؤ (°)",
            "Condong melintang (°)", "Miring horizontal (°)", "کج افقی (°)", "افقي کوږوالی (°)", "Gorizontal qiyalik (°)", "Gorizontal egim (°)",
        ],
        StrKey::SkewV => [
            "Vertical skew (°)", "إمالة رأسية (°)", "Inclinaison V (°)", "Sesgo vertical (°)", "Vert. Neigung (°)", "Dikey eğim (°)",
            "Наклон по верт. (°)", "Inclinação vert. (°)", "Inclinazione V (°)", "垂直扭曲 (°)", "ऊर्ध्वाधर झुकाव (°)", "عمودی جھکاؤ (°)",
            "Condong menegak (°)", "Miring vertikal (°)", "کج عمودی (°)", "عمودي کوږوالی (°)", "Vertikal qiyalik (°)", "Wertikal egim (°)",
        ],
        StrKey::Apply => [
            "Apply", "تطبيق", "Appliquer", "Aplicar", "Anwenden", "Uygula",
            "Применить", "Aplicar", "Applica", "应用", "लागू करें", "لاگو کریں",
            "Gunakan", "Terapkan", "اعمال", "پلي کول", "Qoʻllash", "Ulan",
        ],
        StrKey::Cancel => [
            "Cancel", "إلغاء", "Annuler", "Cancelar", "Abbrechen", "İptal",
            "Отмена", "Cancelar", "Annulla", "取消", "रद्द करें", "منسوخ کریں",
            "Batal", "Batal", "لغو", "لغوه", "Bekor qilish", "Ýatyr",
        ],
        StrKey::Crop => [
            "Crop to Selection", "قص إلى التحديد", "Recadrer la sélection", "Recortar selección", "Auf Auswahl zuschneiden", "Seçime Kırp",
            "Обрезать по выделению", "Cortar seleção", "Ritaglia selezione", "裁剪选区", "चयन पर क्रॉप करें", "انتخاب پر کاٹیں",
            "Pangkas Pilihan", "Pangkas ke Pilihan", "برش به انتخاب", "ټاکنې ته پرې کول", "Tanlov boʻyicha qirqish", "Saýlama boýunça kes",
        ],
        StrKey::RotateCW => [
            "Rotate 90° Right", "تدوير 90° يميناً", "Pivoter 90° droite", "Girar 90° derecha", "90° rechts drehen", "90° Sağa Döndür",
            "Повернуть на 90° вправо", "Girar 90° direita", "Ruota 90° destra", "向右旋转 90°", "90° दाएं घुमाएं", "90° دائیں گھمائیں",
            "Putar 90° Kanan", "Putar 90° Kanan", "چرخش ۹۰° راست", "۹۰° ښي خوا ته تاوول", "90° oʻngga burish", "90° saga öwür",
        ],
        StrKey::RotateCCW => [
            "Rotate 90° Left", "تدوير 90° يساراً", "Pivoter 90° gauche", "Girar 90° izquierda", "90° links drehen", "90° Sola Döndür",
            "Повернуть на 90° влево", "Girar 90° esquerda", "Ruota 90° sinistra", "向左旋转 90°", "90° बाएं घुमाएं", "90° بائیں گھمائیں",
            "Putar 90° Kiri", "Putar 90° Kiri", "چرخش ۹۰° چپ", "۹۰° کیڼ خوا ته تاوول", "90° chapga burish", "90° çepe öwür",
        ],
        StrKey::Rotate180 => [
            "Rotate 180°", "تدوير 180°", "Pivoter 180°", "Girar 180°", "180° drehen", "180° Döndür",
            "Повернуть на 180°", "Girar 180°", "Ruota 180°", "旋转 180°", "180° घुमाएं", "180° گھمائیں",
            "Putar 180°", "Putar 180°", "چرخش ۱۸۰°", "۱۸۰° تاوول", "180° burish", "180° öwür",
        ],
        StrKey::FlipH => [
            "Flip Horizontal", "قلب أفقي", "Retourner horizontalement", "Voltear horizontal", "Horizontal spiegeln", "Yatay Çevir",
            "Отразить по горизонтали", "Inverter horizontal", "Capovolgi orizzontale", "水平翻转", "क्षैतिज पलटें", "افقی الٹیں",
            "Terbalikkan Melintang", "Balik Horizontal", "قرینه افقی", "افقي اړول", "Gorizontal aks", "Gorizontal öwür",
        ],
        StrKey::FlipV => [
            "Flip Vertical", "قلب رأسي", "Retourner verticalement", "Voltear vertical", "Vertikal spiegeln", "Dikey Çevir",
            "Отразить по вертикали", "Inverter vertical", "Capovolgi verticale", "垂直翻转", "ऊर्ध्वाधर पलटें", "عمودی الٹیں",
            "Terbalikkan Menegak", "Balik Vertikal", "قرینه عمودی", "عمودي اړول", "Vertikal aks", "Wertikal öwür",
        ],
        StrKey::RemoveBackground => [
            "Remove Background", "إزالة الخلفية", "Supprimer l'arrière-plan", "Quitar fondo", "Hintergrund entfernen", "Arka Planı Kaldır",
            "Удалить фон", "Remover fundo", "Rimuovi sfondo", "移除背景", "पृष्ठभूमि हटाएं", "پس منظر ہٹائیں",
            "Buang Latar Belakang", "Hapus Latar Belakang", "حذف پس‌زمینه", "شالید لرې کول", "Fonni olib tashlash", "Arka fony aýyr",
        ],
        StrKey::AdjustColors => [
            "Adjust Colors", "تعديل الألوان", "Ajuster les couleurs", "Ajustar colores", "Farben anpassen", "Renkleri Ayarla",
            "Коррекция цвета", "Ajustar cores", "Regola colori", "色彩调整", "रंग समायोजित करें", "رنگ ایڈجسٹ کریں",
            "Laras Warna", "Sesuaikan Warna", "تنظیم رنگ‌ها", "رنګونه سمول", "Ranglarni sozlash", "Reňkleri sazla",
        ],
        StrKey::Brightness => [
            "Brightness", "السطوع", "Luminosité", "Brillo", "Helligkeit", "Parlaklık",
            "Яркость", "Brilho", "Luminosità", "亮度", "चमक", "چمک",
            "Kecerahan", "Kecerahan", "روشنایی", "روښانتیا", "Yorqinlik", "Ýagtylyk",
        ],
        StrKey::Contrast => [
            "Contrast", "التباين", "Contraste", "Contraste", "Kontrast", "Kontrast",
            "Контраст", "Contraste", "Contrasto", "对比度", "कंट्रास्ट", "تضاد",
            "Kontras", "Kontras", "کنتراست", "تضاد", "Kontrast", "Kontrast",
        ],
        StrKey::Saturation => [
            "Saturation", "التشبع", "Saturation", "Saturación", "Sättigung", "Doygunluk",
            "Насыщенность", "Saturação", "Saturazione", "饱和度", "संतृप्ति", "سیچوریشن",
            "Ketepuan", "Saturasi", "اشباع", "مشبوعیت", "Toʻyinganlik", "Doýgunlyk",
        ],
        StrKey::Hue => [
            "Hue", "التدرج اللوني", "Teinte", "Tono", "Farbton", "Renk Tonu",
            "Оттенок", "Matiz", "Tonalità", "色相", "रंगत", "رنگت",
            "Rona", "Rona", "فام", "رنګ درجه", "Tus", "Öwüşgin",
        ],
        StrKey::Filters => [
            "Filters & Effects", "فلاتر وتأثيرات", "Filtres et effets", "Filtros y efectos", "Filter & Effekte", "Filtreler ve Efektler",
            "Фильтры и эффекты", "Filtros e efeitos", "Filtri ed effetti", "滤镜与效果", "फ़िल्टर और प्रभाव", "فلٹرز اور اثرات",
            "Penapis & Kesan", "Filter & Efek", "فیلترها و افکت‌ها", "فلټرونه او اغېزې", "Filtrlar va effektlar", "Filtrler we täsirler",
        ],
        StrKey::GaussianBlur => [
            "Blur", "تمويه غاوسي", "Flou", "Desenfoque", "Weichzeichnen", "Bulanıklık",
            "Размытие", "Desfoque", "Sfocatura", "模糊", "धुंधला", "دھندلا",
            "Kabur", "Buram", "محو کردن", "تتول", "Xiralashtirish", "Bulaşdyrmak",
        ],
        StrKey::Sharpen => [
            "Sharpen", "زيادة الحدة", "Netteté", "Enfocar", "Schärfen", "Keskinleştir",
            "Резкость", "Nitidez", "Nitidezza", "锐化", "तेज़ करें", "تیز کریں",
            "Tajamkan", "Pertajam", "وضوح بیشتر", "تېزول", "Aniqlashtirish", "Ýiteltmek",
        ],
        StrKey::InvertColors => [
            "Invert Colors", "عكس الألوان", "Inverser les couleurs", "Invertir colores", "Farben umkehren", "Renkleri Ters Çevir",
            "Инвертировать цвета", "Inverter cores", "Inverti colori", "反色", "रंग उलटें", "رنگ الٹیں",
            "Songsangkan Warna", "Balikkan Warna", "وارونه کردن رنگ‌ها", "رنګونه سرچپه کول", "Ranglarni teskari qilish", "Reňkleri ters öwür",
        ],
        StrKey::Grayscale => [
            "Grayscale", "تدرج رمادي", "Niveaux de gris", "Escala de grises", "Graustufen", "Gri Tonlama",
            "Оттенки серого", "Tons de cinza", "Scala di grigi", "灰度", "ग्रेस्केल", "سیاہ و سفید",
            "Skala Kelabu", "Skala Abu-abu", "سیاه و سفید", "خړ رنګونه", "Oq-qora", "Çal reňk",
        ],
        StrKey::Sepia => [
            "Sepia", "سيبيا دافئ", "Sépia", "Sepia", "Sepia", "Sepya",
            "Сепия", "Sépia", "Seppia", "棕褐色", "सेपिया", "سیپیا",
            "Sepia", "Sepia", "سپیا", "سیپیا", "Sepiya", "Sepiýa",
        ],
        StrKey::View => [
            "View", "عرض", "Affichage", "Ver", "Ansicht", "Görünüm",
            "Вид", "Exibir", "Visualizza", "视图", "दृश्य", "منظر",
            "Paparan", "Tampilan", "نمایش", "لید", "Koʻrinish", "Görünüş",
        ],
        StrKey::ShowRulers => [
            "Show Rulers", "إظهار المساطر", "Afficher les règles", "Mostrar reglas", "Lineale anzeigen", "Cetvelleri Göster",
            "Показать линейки", "Mostrar réguas", "Mostra righelli", "显示标尺", "रूलर दिखाएं", "اسکیل دکھائیں",
            "Tunjuk Pembaris", "Tampilkan Penggaris", "نمایش خط‌کش‌ها", "خط کشونه ښودل", "Chizgʻichlarni koʻrsatish", "Çyzgyçlary görkez",
        ],
        StrKey::ShowGrid => [
            "Show Gridlines", "إظهار الشبكة", "Afficher la grille", "Mostrar cuadrícula", "Gitterlinien anzeigen", "Kılavuz Çizgileri",
            "Показать сетку", "Mostrar grade", "Mostra griglia", "显示网格线", "ग्रिडलाइन दिखाएं", "گرڈ دکھائیں",
            "Tunjuk Garis Grid", "Tampilkan Garis Kisi", "نمایش خطوط شبکه", "شبکه ښودل", "Toʻr chiziqlarini koʻrsatish", "Tor çyzyklaryny görkez",
        ],
        StrKey::FitWindow => [
            "Fit to Window", "ملاءمة للنافذة", "Ajuster à la fenêtre", "Ajustar a ventana", "An Fenster anpassen", "Pencereye Sığdır",
            "По размеру окна", "Ajustar à janela", "Adatta alla finestra", "适应窗口", "विंडो में फ़िट करें", "ونڈو کے مطابق کریں",
            "Muat ke Tetingkap", "Sesuaikan Jendela", "متناسب با پنجره", "کړکۍ ته برابرول", "Oynaga moslash", "Penjirä sygdyr",
        ],
        StrKey::ResetZoom => [
            "100%", "100%", "100%", "100%", "100%", "100%",
            "100%", "100%", "100%", "100%", "100%", "100%",
            "100%", "100%", "100%", "100%", "100%", "100%",
        ],
        StrKey::TextPlaceholder => [
            "Type text here…", "اكتب النص هنا…", "Saisissez le texte ici…", "Escriba texto aquí…", "Text hier eingeben…", "Metni buraya yazın…",
            "Введите текст здесь…", "Digite o texto aqui…", "Scrivi il testo qui…", "在此输入文字…", "यहाँ टेक्स्ट लिखें…", "یہاں متن لکھیں…",
            "Taip teks di sini…", "Ketik teks di sini…", "متن را اینجا بنویسید…", "دلته متن ولیکئ…", "Matnni bu yerga yozing…", "Teksti şu ýere ýazyň…",
        ],
        StrKey::TextApply => [
            "Place Text", "تثبيت النص", "Placer le texte", "Colocar texto", "Text platzieren", "Metni Yerleştir",
            "Разместить текст", "Inserir texto", "Inserisci testo", "放置文本", "पाठ रखें", "متن لگائیں",
            "Letak Teks", "Tempel Teks", "ثبت متن", "متن ځای پر ځای کول", "Matnni joylashtirish", "Teksti goý",
        ],
        StrKey::TextOpaqueBg => [
            "Opaque background", "خلفية معتمة", "Fond opaque", "Fondo opaco", "Deckender Hintergrund", "Opak arka plan",
            "Непрозрачный фон", "Fundo opaco", "Sfondo opaco", "不透明背景", "अपारदर्शी पृष्ठभूमि", "غیر شفاف پس منظر",
            "Latar belakang legap", "Latar belakang padat", "پس‌زمینه مات", "تیاره شالید", "Shaffof boʻlmagan fon", "Dury däl arka fon",
        ],
        StrKey::Bold => [
            "Bold", "عريض", "Gras", "Negrita", "Fett", "Kalın",
            "Жирный", "Negrito", "Grassetto", "粗体", "बोल्ड", "جلی",
            "Tebal", "Tebal", "ضخیم", "پند", "Qalin", "Galyň",
        ],
        StrKey::Italic => [
            "Italic", "مائل", "Italique", "Cursiva", "Kursiv", "İtalik",
            "Курсив", "Itálico", "Corsivo", "斜体", "इटैलिक", "ترچھا",
            "Condong", "Miring", "کج", "کوږ", "Kursiv", "Ýapgyt",
        ],
        StrKey::Underline => [
            "Underline", "تسطير", "Souligné", "Subrayado", "Unterstrichen", "Altı Çizili",
            "Подчёркнутый", "Sublinhado", "Sottolineato", "下划线", "रेखांकित", "خط کشیدہ",
            "Garis Bawah", "Garis Bawah", "زیرخط", "لاندې کرښه", "Tagiga chizilgan", "Aşagy çyzykly",
        ],
        StrKey::ShapeLine => [
            "Line", "خط", "Ligne", "Línea", "Linie", "Çizgi",
            "Линия", "Linha", "Linea", "直线", "रेखा", "لکیر",
            "Garis", "Garis", "خط", "کرښه", "Chiziq", "Çyzyk",
        ],
        StrKey::ShapeCurve => [
            "Curve", "منحنى", "Courbe", "Curva", "Kurve", "Eğri",
            "Кривая", "Curva", "Curva", "曲线", "वक्र", "خم",
            "Lengkung", "Kurva", "منحنی", "کږه کرښه", "Egri chiziq", "Egri çyzyk",
        ],
        StrKey::ShapeRect => [
            "Rectangle", "مستطيل", "Rectangle", "Rectángulo", "Rechteck", "Dikdörtgen",
            "Прямоугольник", "Retângulo", "Rettangolo", "矩形", "आयत", "مستطیل",
            "Segi Empat", "Persegi Panjang", "مستطیل", "مستطیل", "Toʻrtburchak", "Gönüburçluk",
        ],
        StrKey::ShapeRoundedRect => [
            "Rounded Rectangle", "مستطيل دائري", "Rectangle arrondi", "Rectángulo redondeado", "Abgerundetes Rechteck", "Yuvarlatılmış Dikdörtgen",
            "Скруглённый прямоугольник", "Retângulo arredondado", "Rettangolo arrotondato", "圆角矩形", "गोल आयत", "گول مستطیل",
            "Segi Empat Bulat", "Persegi Sudut Bulat", "مستطیل گرد", "ګرد مستطیل", "Yumaloq toʻrtburchak", "Tegelek burçly",
        ],
        StrKey::ShapeEllipse => [
            "Oval / Circle", "بيضاوي / دائرة", "Ovale / Cercle", "Óvalo / Círculo", "Oval / Kreis", "Oval / Daire",
            "Овал / Круг", "Oval / Círculo", "Ovale / Cerchio", "椭圆 / 圆", "अंडाकार / वृत्त", "بیضوی / دائرہ",
            "Bujur / Bulatan", "Oval / Lingkaran", "بیضی / دایره", "بیضوي / دایره", "Oval / Doira", "Owal / Tegelek",
        ],
        StrKey::ShapeTriangle => [
            "Triangle", "مثلث", "Triangle", "Triángulo", "Dreieck", "Üçgen",
            "Треугольник", "Triângulo", "Triangolo", "三角形", "त्रिभुज", "مثلث",
            "Segi Tiga", "Segitiga", "مثلث", "مثلث", "Uchburchak", "Üçburçluk",
        ],
        StrKey::ShapeRightTriangle => [
            "Right Triangle", "مثلث قائم", "Triangle rectangle", "Triángulo rectángulo", "Rechtwinkliges Dreieck", "Dik Üçgen",
            "Прямоугольный треугольник", "Triângulo retângulo", "Triangolo rettangolo", "直角三角形", "समकोण त्रिभुज", "قائمہ مثلث",
            "Segi Tiga Tepat", "Segitiga Siku-siku", "مثلث قائم‌الزاویه", "قایمه مثلث", "Toʻgʻri uchburchak", "Dik üçburçluk",
        ],
        StrKey::ShapeDiamond => [
            "Diamond", "معيّن", "Losange", "Rombo", "Raute", "Eşkenar Dörtgen",
            "Ромб", "Losango", "Rombo", "菱形", "हीरा", "ہیرے کی شکل",
            "Berlian", "Belah Ketupat", "لوزی", "لوزي", "Romb", "Romb",
        ],
        StrKey::ShapePentagon => [
            "Pentagon", "خماسي", "Pentagone", "Pentágono", "Fünfeck", "Beşgen",
            "Пятиугольник", "Pentágono", "Pentagono", "五边形", "पंचभुज", "پنج گوشہ",
            "Pentagon", "Segi Lima", "پنج‌ضلعی", "پنځه ضلعي", "Beshburchak", "Bäşburçluk",
        ],
        StrKey::ShapeHexagon => [
            "Hexagon", "سداسي", "Hexagone", "Hexágono", "Sechseck", "Altıgen",
            "Шестиугольник", "Hexágono", "Esagono", "六边形", "षट्भुज", "شش گوشہ",
            "Heksagon", "Segi Enam", "شش‌ضلعی", "شپږ ضلعي", "Oltiburchak", "Altyburçluk",
        ],
        StrKey::ShapeArrowRight => [
            "Right Arrow", "سهم يمين", "Flèche droite", "Flecha derecha", "Pfeil rechts", "Sağ Ok",
            "Стрелка вправо", "Seta direita", "Freccia destra", "右箭头", "दायां तीर", "دایاں تیر",
            "Anak Panah Kanan", "Panah Kanan", "پیکان راست", "ښی غشی", "Oʻng strelka", "Sag ok",
        ],
        StrKey::ShapeArrowLeft => [
            "Left Arrow", "سهم يسار", "Flèche gauche", "Flecha izquierda", "Pfeil links", "Sol Ok",
            "Стрелка влево", "Seta esquerda", "Freccia sinistra", "左箭头", "बायां तीर", "بایاں تیر",
            "Anak Panah Kiri", "Panah Kiri", "پیکان چپ", "کیڼ غشی", "Chap strelka", "Çep ok",
        ],
        StrKey::ShapeArrowUp => [
            "Up Arrow", "سهم أعلى", "Flèche haut", "Flecha arriba", "Pfeil oben", "Yukarı Ok",
            "Стрелка вверх", "Seta cima", "Freccia su", "上箭头", "ऊपर तीर", "اوپر تیر",
            "Anak Panah Atas", "Panah Atas", "پیکان بالا", "پورته غشی", "Yuqori strelka", "Ýokary ok",
        ],
        StrKey::ShapeArrowDown => [
            "Down Arrow", "سهم أسفل", "Flèche bas", "Flecha abajo", "Pfeil unten", "Aşağı Ok",
            "Стрелка вниз", "Seta baixo", "Freccia giù", "下箭头", "नीचे तीर", "نیچے تیر",
            "Anak Panah Bawah", "Panah Bawah", "پیکان پایین", "ښکته غشی", "Pastki strelka", "Aşak ok",
        ],
        StrKey::ShapeStar4 => [
            "4-Point Star", "نجمة رباعية", "Étoile 4 branches", "Estrella 4 puntas", "4-Zack-Stern", "4 Köşeli Yıldız",
            "Звезда (4 луча)", "Estrela 4 pontas", "Stella 4 punte", "四角星", "4-कोना तारा", "4 کونوں والا ستارہ",
            "Bintang 4 Bucu", "Bintang 4 Sisi", "ستاره ۴ پر", "څلور څنډه ستوری", "4 qirrali yulduz", "4 burçly ýyldyz",
        ],
        StrKey::ShapeStar5 => [
            "5-Point Star", "نجمة خماسية", "Étoile 5 branches", "Estrella 5 puntas", "5-Zack-Stern", "5 Köşeli Yıldız",
            "Звезда (5 лучей)", "Estrela 5 pontas", "Stella 5 punte", "五角星", "5-कोना तारा", "5 کونوں والا ستارہ",
            "Bintang 5 Bucu", "Bintang 5 Sisi", "ستاره ۵ پر", "پنځه څنډه ستوری", "5 qirrali yulduz", "5 burçly ýyldyz",
        ],
        StrKey::ShapeStar6 => [
            "6-Point Star", "نجمة سداسية", "Étoile 6 branches", "Estrella 6 puntas", "6-Zack-Stern", "6 Köşeli Yıldız",
            "Звезда (6 лучей)", "Estrela 6 pontas", "Stella 6 punte", "六角星", "6-कोना तारा", "6 کونوں والا ستارہ",
            "Bintang 6 Bucu", "Bintang 6 Sisi", "ستاره ۶ پر", "شپږ څنډه ستوری", "6 qirrali yulduz", "6 burçly ýyldyz",
        ],
        StrKey::ShapeCalloutRect => [
            "Speech Bubble", "فقاعة حديث", "Bulle de texte", "Globo de texto", "Sprechblase", "Konuşma Balonu",
            "Выноска", "Balão de fala", "Fumetto", "矩形标注", "संवाद बुलबुला", "مکالمہ بلبلہ",
            "Buih Perbualan", "Balon Bicara", "حباب گفتگو", "د خبرو ببل", "Izoh pufagi", "Gepleşik köpügi",
        ],
        StrKey::ShapeCalloutOval => [
            "Oval Callout", "فقاعة دائرية", "Bulle ovale", "Globo ovalado", "Ovale Sprechblase", "Oval Balon",
            "Овальная выноска", "Balão oval", "Fumetto ovale", "椭圆标注", "अंडाकार बुलबुला", "بیضوی بلبلہ",
            "Buih Bujur", "Balon Oval", "حباب بیضی", "بیضوي ببل", "Oval izoh", "Owal köpük",
        ],
        StrKey::ShapeHeart => [
            "Heart", "قلب", "Cœur", "Corazón", "Herz", "Kalp",
            "Сердце", "Coração", "Cuore", "心形", "दिल", "دل",
            "Hati", "Hati", "قلب", "زړه", "Yurak", "Ýürek",
        ],
        StrKey::ShapeLightning => [
            "Lightning", "برق", "Éclair", "Rayo", "Blitz", "Şimşek",
            "Молния", "Raio", "Fulmine", "闪电", "बिजली", "بجلی",
            "Kilat", "Petir", "صاعقه", "برېښنا", "Chaqmoq", "Ýyldyrym",
        ],
        StrKey::ShapePolygon => [
            "Polygon", "مضلع حر", "Polygone", "Polígono", "Polygon", "Çokgen",
            "Многоугольник", "Polígono", "Poligono", "多边形", "बहुभुज", "کثیر الاضلاع",
            "Poligon", "Poligon", "چندضلعی", "څو ضلعي", "Koʻpburchak", "Köpburçluk",
        ],
        StrKey::ResetCounter => [
            "Reset to 1", "إعادة الترقيم لـ 1", "Réinitialiser à 1", "Reiniciar a 1", "Auf 1 zurücksetzen", "1'e Sıfırla",
            "Сбросить на 1", "Redefinir para 1", "Reimposta a 1", "重置为 1", "1 पर रीसेट करें", "1 پر ری سیٹ کریں",
            "Set Semula ke 1", "Atur Ulang ke 1", "بازنشانی به ۱", "۱ ته بیا تنظیمول", "1 ga qaytarish", "1-e gaýtar",
        ],
        StrKey::About => [
            "About Sadeem Image Editor", "حول محرر صور سديم", "À propos de l'Éditeur d'images Sadeem", "Acerca del Editor de imágenes Sadeem", "Über Sadeem Bildeditor", "Sadeem Görüntü Düzenleyici Hakkında",
            "О Редакторе изображений Sadeem", "Sobre o Editor de Imagens Sadeem", "Informazioni su Editor di immagini Sadeem", "关于 Sadeem 图像编辑器", "सदीम छवि संपादक के बारे में", "سدیم تصویری ایڈیٹر کے بارے میں",
            "Perihal Penyunting Imej Sadeem", "Tentang Editor Gambar Sadeem", "درباره ویرایشگر تصویر سدیم", "د سدیم انځور سموونکي په اړه", "Sadeem Rasm Muharriri haqida", "Sadeem Surat Redaktory barada",
        ],
        StrKey::AboutSummary => [
            "Fast native Rust + GTK4/Libadwaita image editor, drawing & offline AI studio for Sadeem OS.",
            "محرر صور واستوديو رسم وذكاء اصطناعي محلي فائق السرعة بلغة Rust وGTK4/Libadwaita لنظام سديم.",
            "Éditeur d'images, studio de dessin et d'IA locale rapide en Rust + GTK4/Libadwaita pour Sadeem OS.",
            "Editor de imágenes, estudio de dibujo e IA local en Rust + GTK4/Libadwaita para Sadeem OS.",
            "Schneller nativer Rust + GTK4/Libadwaita Bildeditor mit Mal- und Offline-KI-Studio für Sadeem OS.",
            "Sadeem OS için Rust + GTK4/Libadwaita ile yazılmış hızlı yerel görüntü düzenleyici ve çevrimdışı YZ stüdyosu.",
            "Быстрый нативный редактор изображений, рисования и офлайн-ИИ на Rust + GTK4/Libadwaita для Sadeem OS.",
            "Editor de imagens, pintura e estúdio de IA offline em Rust + GTK4/Libadwaita para Sadeem OS.",
            "Editor di immagini, disegno e studio IA offline veloce in Rust + GTK4/Libadwaita per Sadeem OS.",
            "为 Sadeem OS 打造的原生高性能 Rust + GTK4/Libadwaita 图像编辑、绘图与本地 AI 工作室。",
            "Sadeem OS के लिए तेज़ नेटिव Rust + GTK4/Libadwaita छवि संपादक, ड्रॉइंग और ऑफ़लाइन AI स्टूडियो।",
            "سدیم او ایس کے لیے Rust + GTK4/Libadwaita پر مبنی تیز رفتار تصویری ایڈیٹر اور آف لائن AI اسٹوڈیو۔",
            "Penyunting imej, studio lukisan dan AI luar talian natif Rust + GTK4/Libadwaita untuk Sadeem OS.",
            "Editor gambar, studio melukis, dan AI luring natif Rust + GTK4/Libadwaita untuk Sadeem OS.",
            "ویرایشگر تصویر، استودیوی نقاشی و هوش مصنوعی محلی سریع با Rust و GTK4/Libadwaita برای سیستم‌عامل سدیم.",
            "د سدیم OS لپاره په Rust + GTK4/Libadwaita جوړ شوی چټک د انځور سموونکی او سیمه‌ییز AI سټوډیو.",
            "Sadeem OS uchun Rust + GTK4/Libadwaita asosidagi tezkor rasm muharriri va oflayn AI studiyasi.",
            "Sadeem OS üçin Rust + GTK4/Libadwaita bilen döredilen çalt surat redaktory we oflaýn AI studiýasy.",
        ],
        StrKey::TransparentBg => [
            "Transparent", "خلفية شفافة", "Transparent", "Transparente", "Transparent", "Saydam",
            "Прозрачный", "Transparente", "Trasparente", "透明", "पारदर्शी", "شفاف",
            "Lutsinar", "Transparan", "شفاف", "روڼ", "Shaffof", "Dury",
        ],
        StrKey::WhiteBg => [
            "White", "خلفية بيضاء", "Blanc", "Blanco", "Weiß", "Beyaz",
            "Белый", "Branco", "Bianco", "白色", "सफ़ेद", "سفید",
            "Putih", "Putih", "سفید", "سپین", "Oq", "Ak",
        ],
        StrKey::CommitShape => [
            "Commit", "تثبيت", "Valider", "Aplicar", "Übernehmen", "Onayla",
            "Применить", "Confirmar", "Conferma", "确认", "लागू करें", "تثبیت کریں",
            "Sahkan", "Terapkan", "تأیید", "تایید", "Tasdiqlash", "Tassykla",
        ],
        StrKey::SavedOk => [
            "Saved", "تم الحفظ", "Enregistré", "Guardado", "Gespeichert", "Kaydedildi",
            "Сохранено", "Salvo", "Salvato", "已保存", "सहेजा गया", "محفوظ ہو گیا",
            "Disimpan", "Tersimpan", "ذخیره شد", "خوندي شو", "Saqlandi", "Ýatda saklandy",
        ],
        StrKey::ErrorTitle => [
            "Error", "خطأ", "Erreur", "Error", "Fehler", "Hata",
            "Ошибка", "Erro", "Errore", "错误", "त्रुटि", "خرابی",
            "Ralat", "Kesalahan", "خطا", "تېروتنه", "Xato", "Ýalňyşlyk",
        ],
        StrKey::UnsavedTitle => [
            "Save changes?", "هل تريد حفظ التغييرات؟", "Enregistrer les modifications ?", "¿Guardar cambios?", "Änderungen speichern?", "Değişiklikler kaydedilsin mi?",
            "Сохранить изменения?", "Salvar alterações?", "Salvare le modifiche?", "保存更改？", "बदलाव सहेजें?", "تبدیلیاں محفوظ کریں؟",
            "Simpan perubahan?", "Simpan perubahan?", "تغییرات ذخیره شوند؟", "بدلونونه خوندي شي؟", "Oʻzgarishlarni saqlaysizmi?", "Üýtgeşmeleri ýatda saklamalymy?",
        ],
        StrKey::UnsavedBody => [
            "Your canvas has unsaved edits.", "تحتوي اللوحة على تعديلات غير محفوظة.", "Votre canevas contient des modifications non enregistrées.", "Su lienzo tiene cambios sin guardar.", "Ihre Leinwand enthält ungespeicherte Änderungen.", "Tuvalinizde kaydedilmemiş değişiklikler var.",
            "На холсте есть несохранённые изменения.", "Sua tela tem alterações não salvas.", "La tela contiene modifiche non salvate.", "您的画布有未保存的更改。", "आपके कैनवास में असहेजे बदलाव हैं।", "آپ کے کینوس میں غیر محفوظ تبدیلیاں ہیں۔",
            "Kanvas anda mempunyai suntingan belum disimpan.", "Kanvas Anda memiliki perubahan yang belum disimpan.", "بوم شما تغییرات ذخیره نشده دارد.", "ستاسو کینوس ناخوندي شوي بدلونونه لري.", "Matoda saqlanmagan oʻzgarishlar bor.", "Tuwalyňyzda ýatda saklanmadyk üýtgeşmeler bar.",
        ],
        StrKey::Discard => [
            "Discard", "تجاهل", "Ignorer", "Descartar", "Verwerfen", "Vazgeç",
            "Не сохранять", "Descartar", "Scarta", "放弃", "छोड़ें", "ترک کریں",
            "Buang", "Buang", "نادیده گرفتن", "پرېښودل", "Bekor qilish", "Taşla",
        ],
        StrKey::NewTab => [
            "New Tab", "لسان جديد", "Nouvel onglet", "Nueva pestaña", "Neuer Tab", "Yeni Sekme",
            "Новая вкладка", "Nova aba", "Nuova scheda", "新建标签页", "नया टैब", "نیا ٹیب",
            "Tab Baharu", "Tab Baru", "زبانه جدید", "نوی ټب", "Yangi oyna", "Täze sahypa",
        ],
        StrKey::OriginalProtectedTitle => [
            "Original Image Protected", "الصورة الأصلية محمية", "Image originale protégée", "Imagen original protegida", "Originalbild geschützt", "Orijinal Görüntü Korumalı",
            "Оригинал защищён", "Imagem original protegida", "Immagine originale protetta", "原始图像受保护", "मूल छवि सुरक्षित है", "اصل تصویر محفوظ ہے",
            "Imej Asal Dilindungi", "Gambar Asli Dilindungi", "تصویر اصلی محافظت شده است", "اصلي انځور خوندي دی", "Asl rasm himoyalangan", "Asyl surat goralan",
        ],
        StrKey::OriginalProtectedBody => [
            "You are about to edit the original photo layer. Would you like to create a new layer above it (recommended) or unlock the original?",
            "أنت على وشك التعديل مباشرةً على الصورة الأصلية. هل تفضّل إنشاء طبقة جديدة فوقها للحفاظ على الأصل (مستحسن)، أم فتح قفل الأصل للتعديل المباشر؟",
            "Vous êtes sur le point de modifier l'image originale. Créer un nouveau calque au-dessus (recommandé) ou déverrouiller l'original ?",
            "Está a punto de editar la foto original. ¿Desea crear una nueva capa encima (recomendado) o desbloquear el original?",
            "Sie bearbeiten das Originalbild. Möchten Sie eine neue Ebene darüber erstellen (empfohlen) oder das Original entsperren?",
            "Orijinal fotoğrafı düzenlemek üzeresiniz. Üzerine yeni bir katman eklemek (önerilen) mi yoksa kilidi açmak mı istersiniz?",
            "Вы собираетесь изменить исходный слой. Создать новый слой сверху (рекомендуется) или разблокировать оригинал?",
            "Você está prestes a editar a foto original. Deseja criar uma nova camada acima (recomendado) ou desbloquear o original?",
            "Stai per modificare l'immagine originale. Vuoi creare un nuovo livello sopra (consigliato) o sbloccare l'originale?",
            "您即将直接编辑原始图像。要在上方新建图层（推荐）还是解锁原始图层？",
            "आप मूल फ़ोटो को संपादित करने जा रहे हैं। क्या ऊपर नई परत बनाएं (अनुशंसित) या मूल को अनलॉक करें?",
            "آپ اصل تصویر میں ترمیم کرنے والے ہیں۔ کیا اس کے اوپر نئی پرت بنائیں (تجویز کردہ) یا اصل کا تالا کھولیں؟",
            "Anda bakal menyunting foto asal. Cipta lapisan baharu di atas (disyorkan) atau buka kunci imej asal?",
            "Anda akan mengedit foto asli. Buat lapisan baru di atasnya (disarankan) atau buka kunci gambar asli?",
            "در حال ویرایش مستقیم تصویر اصلی هستید. آیا لایه جدیدی روی آن ایجاد شود (پیشنهادی) یا قفل تصویر اصلی باز شود؟",
            "تاسو غواړئ اصلي انځور سم کړئ. آیا پر سر یې نوې طبقه جوړه شي (سپارښتنه کیږي) که اصلي خلاص شي؟",
            "Siz asl rasmni tahrirlamoqchisiz. Ustiga yangi qatlam qoʻshilsinmi (tavsiya etiladi) yoki asl qulfi ochilsinmi?",
            "Asyl suraty üýtgetjek bolýarsyňyz. Üstünde täze gatlak döretmelimi (maslahat berilýär) ýa-da gulpy açmalymy?",
        ],
        StrKey::AddNewLayerAbove => [
            "New Layer Above (Recommended)", "طبقة جديدة فوق الأصل (مستحسن)", "Nouveau calque (recommandé)", "Nueva capa encima (recomendado)", "Neue Ebene darüber (empfohlen)", "Üste Yeni Katman (Önerilen)",
            "Новый слой сверху (рек.)", "Nova camada (recomendado)", "Nuovo livello (consigliato)", "新建上方图层（推荐）", "ऊपर नई परत (अनुशंसित)", "اوپر نئی پرت (تجویز کردہ)",
            "Lapisan Baharu (Disyorkan)", "Lapisan Baru (Disarankan)", "لایه جدید روی آن (پیشنهادی)", "پر سر نوې طبقه (سپارښتنه)", "Yangi qatlam (tavsiya)", "Täze gatlak (maslahat)",
        ],
        StrKey::UnlockOriginal => [
            "Unlock Original", "فتح قفل الأصل", "Déverrouiller l'original", "Desbloquear original", "Original entsperren", "Kilidi Aç",
            "Разблокировать", "Desbloquear original", "Sblocca originale", "解锁原图", "अनलॉक करें", "تالا کھولیں",
            "Buka Kunci Asal", "Buka Kunci Asli", "باز کردن قفل اصل", "اصلي خلاصول", "Qulfni ochish", "Gulpy aç",
        ],
        StrKey::LayerMask => [
            "Layer Mask", "قناع الطبقة (Mask)", "Masque de calque", "Máscara de capa", "Ebenenmaske", "Katman Maskesi",
            "Маска слоя", "Máscara de camada", "Maschera livello", "图层蒙版", "परत मास्क", "پرت ماسک",
            "Topeng Lapisan", "Masker Lapisan", "ماسک لایه", "د طبقې ماسک", "Qatlam niqobi", "Gatlak maskasy",
        ],
        StrKey::AddMask => [
            "Add Mask", "إضافة قناع", "Ajouter un masque", "Añadir máscara", "Maske hinzufügen", "Maske Ekle",
            "Добавить маску", "Adicionar máscara", "Aggiungi maschera", "添加蒙版", "मास्क जोड़ें", "ماسک شامل کریں",
            "Tambah Topeng", "Tambah Masker", "افزودن ماسک", "ماسک زیاتول", "Niqob qoʻshish", "Maska goş",
        ],
        StrKey::AddMaskFromSelection => [
            "Mask from Selection", "قناع من التحديد", "Masque depuis sélection", "Máscara de selección", "Maske aus Auswahl", "Seçimden Maske",
            "Маска из выделения", "Máscara da seleção", "Maschera da selezione", "从选区创建蒙版", "चयन से मास्क", "انتخاب سے ماسک",
            "Topeng dari Pilihan", "Masker dari Pilihan", "ماسک از انتخاب", "له ټاکنې ماسک", "Tanlovdan niqob", "Saýlamadan maska",
        ],
        StrKey::InvertMask => [
            "Invert Mask", "عكس القناع", "Inverser le masque", "Invertir máscara", "Maske umkehren", "Maskeyi Ters Çevir",
            "Инвертировать маску", "Inverter máscara", "Inverti maschera", "反相蒙版", "मास्क उलटें", "ماسک الٹیں",
            "Songsangkan Topeng", "Balikkan Masker", "وارونه کردن ماسک", "ماسک سرچپه کول", "Niqobni teskari qilish", "Maskany ters öwür",
        ],
        StrKey::DeleteMask => [
            "Remove Mask", "إزالة القناع", "Supprimer le masque", "Eliminar máscara", "Maske entfernen", "Maskeyi Kaldır",
            "Удалить маску", "Remover máscara", "Rimuovi maschera", "移除蒙版", "मास्क हटाएं", "ماسک ہٹائیں",
            "Buang Topeng", "Hapus Masker", "حذف ماسک", "ماسک لرې کول", "Niqobni oʻchirish", "Maskany aýyr",
        ],
        StrKey::EditingMaskHint => [
            "Editing Mask (White reveals, Black hides)", "تحرير القناع (الأبيض يُظهر والأسود يُخفي)", "Édition masque (Blanc révèle, Noir masque)", "Editando máscara (Blanco muestra, Negro oculta)", "Maske bearbeiten (Weiß zeigt, Schwarz verbirgt)", "Maske Düzenleniyor (Beyaz gösterir, Siyah gizler)",
            "Редактирование маски (белый показывает, чёрный скрывает)", "Editando máscara (Branco revela, Preto oculta)", "Modifica maschera (Bianco mostra, Nero nasconde)", "编辑蒙版（白色显示，黑色隐藏）", "मास्क संपादन (सफ़ेद दिखाता है, काला छिपाता है)", "ماسک ترمیم (سفید ظاہر، سیاہ پوشیدہ)",
            "Menyunting Topeng (Putih dedah, Hitam sembunyi)", "Mengedit Masker (Putih tampil, Hitam sembunyi)", "ویرایش ماسک (سفید آشکار، سیاه پنهان)", "د ماسک سمون (سپین ښکاره، تور پټ)", "Niqob tahriri (Oq koʻrsatadi, Qora yashiradi)", "Maska redaktirlenýär (Ak görkezýär, Gara gizleýär)",
        ],
        StrKey::AddAdjustmentLayer => [
            "Add Lighting / Adjustment Layer", "إضافة طبقة إضاءة وتعديل", "Ajouter calque de réglage", "Añadir capa de ajuste", "Einstellungsebene hinzufügen", "Ayar / Işık Katmanı Ekle",
            "Слой света и коррекции", "Adicionar camada de ajuste", "Aggiungi livello regolazione", "添加光影/调整图层", "प्रकाश / समायोजन परत जोड़ें", "روشنی / ایڈجسٹمنٹ پرت شامل کریں",
            "Tambah Lapisan Pelarasan", "Tambah Lapisan Penyesuaian", "افزودن لایه نور و تنظیم", "د رڼا او سمون طبقه زیاتول", "Yorugʻlik/sozlash qatlami", "Ýagtylyk/sazlama gatlagy",
        ],
        StrKey::LightingAndColor => [
            "Lighting & Color", "الإضاءة والألوان", "Lumière et couleur", "Luz y color", "Licht & Farbe", "Işık ve Renk",
            "Свет и цвет", "Luz e cor", "Luce e colore", "光影与色彩", "प्रकाश और रंग", "روشنی اور رنگ",
            "Cahaya & Warna", "Cahaya & Warna", "نور و رنگ", "رڼا او رنګ", "Yorugʻlik va rang", "Ýagtylyk we reňk",
        ],
        StrKey::Exposure => [
            "Exposure", "التعريض", "Exposition", "Exposición", "Belichtung", "Pozlama",
            "Экспозиция", "Exposição", "Esposizione", "曝光", "एक्सपोज़र", "ایکسپوژر",
            "Pendedahan", "Eksposur", "نوردهی", "رڼا اندازه", "Ekspozitsiya", "Ekspozisiýa",
        ],
        StrKey::Warmth => [
            "Warmth", "دفء الألوان", "Chaleur", "Calidez", "Wärme", "Sıcaklık",
            "Теплота", "Calor", "Calore", "色温", "गर्माहट", "گرمی",
            "Kehangatan", "Kehangatan", "گرمای رنگ", "د رنګ تودوخه", "Iliqlik", "Ýylylyk",
        ],
        StrKey::Shadows => [
            "Shadows", "الظلال", "Ombres", "Sombras", "Schatten", "Gölgeler",
            "Тени", "Sombras", "Ombre", "阴影", "छाया", "سائے",
            "Bayang", "Bayangan", "سایه‌ها", "سیوري", "Soyalar", "Kölegeler",
        ],
        StrKey::Highlights => [
            "Highlights", "الإضاءات الساطعة", "Hautes lumières", "Altas luces", "Lichter", "Parlak Alanlar",
            "Света", "Realces", "Luci", "高光", "हाइलाइट्स", "روشن حصے",
            "Sorotan", "Sorotan", "نورهای شدید", "روښانه برخې", "Yorqin joylar", "Ýagty ýerler",
        ],
        StrKey::Vignette => [
            "Vignette", "تظليل الحواف", "Vignettage", "Viñeta", "Vignette", "Vinyet",
            "Виньетка", "Vinheta", "Vignettatura", "暗角", "विग्नेट", "وینیٹ",
            "Vinyet", "Vinyet", "وینیت", "څنډې تیاره کول", "Vinyetka", "Winýetka",
        ],
        StrKey::LayerEffects => [
            "Layer Effects (fx)", "مؤثرات الطبقة (fx)", "Effets de calque (fx)", "Efectos de capa (fx)", "Ebeneneffekte (fx)", "Katman Efektleri (fx)",
            "Эффекты слоя (fx)", "Efeitos de camada (fx)", "Effetti livello (fx)", "图层效果 (fx)", "परत प्रभाव (fx)", "پرت کے اثرات (fx)",
            "Kesan Lapisan (fx)", "Efek Lapisan (fx)", "افکت‌های لایه (fx)", "د طبقې اغېزې (fx)", "Qatlam effektlari (fx)", "Gatlak täsirleri (fx)",
        ],
        StrKey::DropShadow => [
            "Drop Shadow", "ظل خارجي", "Ombre portée", "Sombra paralela", "Schlagschatten", "Alt Gölge",
            "Тень", "Sombra projetada", "Ombra esterna", "投影", "ड्रॉप शैडो", "سایہ",
            "Bayang Jatuh", "Bayangan", "سایه", "بهرنی سیوری", "Soya", "Kölege",
        ],
        StrKey::OuterGlow => [
            "Outer Glow", "توهّج خارجي", "Lueur externe", "Resplandor exterior", "Schein nach außen", "Dış Işıma",
            "Внешнее свечение", "Brilho externo", "Bagliore esterno", "外发光", "बाहरी चमक", "بیرونی چمک",
            "Cahaya Luar", "Cahaya Luar", "درخشش بیرونی", "بهرنۍ ځلا", "Tashqi porlash", "Daşky ýalkym",
        ],
        StrKey::OuterStroke => [
            "Outer Stroke", "حد خارجي", "Contour externe", "Trazo exterior", "Kontur außen", "Dış Çizgi",
            "Обводка", "Contorno externo", "Traccia esterna", "描边", "बाहरी स्ट्रोक", "بیرونی لکیر",
            "Garis Luar", "Garis Tepi", "حاشیه بیرونی", "بهرنۍ کرښه", "Tashqi chegara", "Daşky çyzyk",
        ],
        StrKey::SelectionActive => [
            "Selection active", "يوجد تحديد نشط", "Sélection active", "Selección activa", "Auswahl aktiv", "Aktif seçim",
            "Активное выделение", "Seleção ativa", "Selezione attiva", "选区已激活", "चयन सक्रिय", "انتخاب فعال ہے",
            "Pilihan aktif", "Pilihan aktif", "انتخاب فعال است", "ټاکنه فعاله ده", "Faol tanlov", "Işjeň saýlama",
        ],
        StrKey::CopyToNewLayer => [
            "Copy to New Layer", "نسخ لطبقة جديدة", "Copier vers un calque", "Copiar a nueva capa", "In neue Ebene kopieren", "Yeni Katmana Kopyala",
            "На новый слой", "Copiar para nova camada", "Copia su nuovo livello", "复制到新图层", "नई परत में कॉपी करें", "نئی پرت میں کاپی کریں",
            "Salin ke Lapisan Baharu", "Salin ke Lapisan Baru", "کپی به لایه جدید", "نوې طبقې ته کاپي", "Yangi qatlamga nusxa", "Täze gatlaga göçür",
        ],
        StrKey::BlurGaussian => [
            "Soft Blur", "تمويه ناعم", "Flou doux", "Desenfoque suave", "Weichzeichner", "Yumuşak Bulanıklık",
            "Мягкое размытие", "Desfoque suave", "Sfocatura morbida", "柔和模糊", "सॉफ्ट ब्लर", "نرم دھندلاہٹ",
            "Kabur Lembut", "Buram Halus", "محو نرم", "نرم تتوالی", "Yumshoq xiralik", "Ýumşak bulaşyklyk",
        ],
        StrKey::BlurPixelate => [
            "Pixelate / Mosaic", "تعتيم بكسلي", "Pixelliser", "Pixelar", "Verpixeln", "Pikselleştir",
            "Пикселизация", "Pixelizar", "Pixel", "马赛克", "पिक्सेलेट", "پکسل",
            "Piksel", "Piksel", "پیکسلی", "پکسل", "Piksellash", "Piksellemek",
        ],
        StrKey::BlurSmudge => [
            "Frosted Blur", "تمويه ضبابي", "Flou givré", "Desenfoque esmerilado", "Mattglas-Effekt", "Buzlu Cam",
            "Матовое стекло", "Desfoque fosco", "Sfocatura satinata", "磨砂模糊", "फ्रॉस्टेड ब्लर", "دھندلا شیشہ",
            "Kabur Beku", "Buram Buram", "محو مات", "تت شیشه", "Muzli xiralik", "Buzly bulaşyk",
        ],
        StrKey::Strength => [
            "Strength", "الشدة", "Intensité", "Intensidad", "Stärke", "Şiddet",
            "Сила", "Força", "Intensità", "强度", "तीव्रता", "شدت",
            "Kekuatan", "Kekuatan", "شدت", "قوت", "Kuch", "Güýç",
        ],
        StrKey::ShapeOutlineOnly => [
            "Outline", "مفرّغ", "Contour", "Contorno", "Umriss", "Çerçeve",
            "Контур", "Contorno", "Contorno", "空心", "रूपरेखा", "خالی",
            "Garis", "Garis", "توخالی", "تش", "Chegara", "Boş",
        ],
        StrKey::ShapeFillOnly => [
            "Filled", "مصمت", "Plein", "Relleno", "Gefüllt", "Dolu",
            "Заливка", "Preenchido", "Pieno", "实心", "भरा हुआ", "بھرا ہوا",
            "Penuh", "Penuh", "توپر", "ډک", "Toʻliq", "Doly",
        ],
        StrKey::ShapeBoth => [
            "Outline + Fill", "حد + تعبئة", "Contour + fond", "Borde + relleno", "Rand + Füllung", "Çizgi + Dolgu",
            "Контур + заливка", "Borda + fundo", "Bordo + riemp.", "描边+填充", "रेखा + भराव", "خط + رنگ",
            "Garis + Isi", "Garis + Isi", "خط + رنگ", "کرښه + ډکول", "Chiziq + toʻldirish", "Çyzyk + doly",
        ],
        StrKey::ApplyCrop => [
            "Apply Crop (Enter)", "تطبيق القص (Enter)", "Appliquer recadrage", "Aplicar recorte", "Zuschneiden", "Kırpmayı Uygula",
            "Применить обрезку", "Aplicar corte", "Applica ritaglio", "应用裁剪", "क्रॉप लागू करें", "کٹائی لاگو کریں",
            "Gunakan Pangkas", "Terapkan Pangkas", "اعمال برش", "پرې کول پلي کړئ", "Qirqishni qoʻllash", "Kesmäni ulan",
        ],
        StrKey::CropFree => [
            "Free", "حر", "Libre", "Libre", "Frei", "Serbest",
            "Свободно", "Livre", "Libero", "自由", "मुक्त", "آزاد",
            "Bebas", "Bebas", "آزاد", "آزاد", "Erkin", "Erkin",
        ],
        StrKey::CropSquare => [
            "Square 1:1", "مربع 1:1", "Carré 1:1", "Cuadrado 1:1", "Quadrat 1:1", "Kare 1:1",
            "Квадрат 1:1", "Quadrado 1:1", "Quadrato 1:1", "正方形 1:1", "वर्ग 1:1", "مربع 1:1",
            "Segi Empat 1:1", "Persegi 1:1", "مربع ۱:۱", "مربع ۱:۱", "Kvadrat 1:1", "Kwadrat 1:1",
        ],
        StrKey::AiBgTitle => [
            "Smart & Local AI Background Removal", "إزالة الخلفية بالذكاء الاصطناعي المحلي", "Suppression d'arrière-plan IA locale", "Eliminación de fondo con IA local", "Lokale KI-Hintergrundentfernung", "Yerel Yapay Zekâ Arka Plan Kaldırma",
            "Удаление фона локальным ИИ", "Remoção de fundo com IA local", "Rimozione sfondo IA locale", "本地 AI 智能抠图", "स्थानीय AI पृष्ठभूमि हटाना", "مقامی AI پس منظر ہٹانا",
            "Pembuangan Latar Belakang AI Tempatan", "Hapus Latar Belakang AI Lokal", "حذف پس‌زمینه با هوش مصنوعی محلی", "د سیمه‌ییز AI شالید لرې کول", "Mahalliy AI fon olib tashlash", "Ýerli AI arka fon aýyrmak",
        ],
        StrKey::AiBgDesc => [
            "Applies the cutout as a non-destructive Layer Mask so you can refine any edge with a brush. Local AI models download once and work 100% offline forever.",
            "يُطبَّق العزل كقناع طبقة (Mask) غير مدمّر حتى تحافظ على الأصل وتعدّل أي حافة بالفرشاة. نماذج الذكاء الاصطناعي تُنزَّل مرة واحدة وتعمل محلياً 100% بدون إنترنت للأبد.",
            "Applique le détourage comme masque de calque non destructif. Les modèles IA locaux se téléchargent une fois et fonctionnent 100 % hors ligne.",
            "Aplica el recorte como máscara de capa no destructiva. Los modelos de IA local se descargan una vez y funcionan 100 % sin conexión.",
            "Wendet den Ausschnitt als zerstörungsfreie Ebenenmaske an. Lokale KI-Modelle werden einmalig geladen und laufen 100 % offline.",
            "Kesimi tahribatsız katman maskesi olarak uygular. Yerel YZ modelleri bir kez indirilir ve %100 çevrimdışı çalışır.",
            "Применяет результат как неразрушающую маску слоя. Локальные ИИ-модели загружаются один раз и работают 100% офлайн.",
            "Aplica o recorte como máscara de camada não destrutiva. Os modelos de IA local são baixados uma vez e funcionam 100% offline.",
            "Applica lo scontorno come maschera di livello non distruttiva. I modelli IA locali si scaricano una volta e funzionano 100% offline.",
            "将抠图结果应用为无损图层蒙版，可随时用画笔微调边缘。本地 AI 模型仅需下载一次，永久离线运行。",
            "कटआउट को गैर-विनाशकारी परत मास्क के रूप में लागू करता है। स्थानीय AI मॉडल एक बार डाउनलोड होकर 100% ऑफ़लाइन काम करते हैं।",
            "کٹ آؤٹ کو غیر تباہ کن پرت ماسک کے طور پر لاگو کرتا ہے۔ مقامی AI ماڈلز ایک بار ڈاؤن لوڈ ہو کر 100% آف لائن کام کرتے ہیں۔",
            "Menggunakan potongan sebagai Topeng Lapisan tanpa merosakkan asal. Model AI tempatan dimuat turun sekali dan berfungsi 100% luar talian.",
            "Menerapkan potongan sebagai Masker Lapisan non-destruktif. Model AI lokal diunduh sekali dan bekerja 100% offline.",
            "برش را به صورت ماسک لایه غیرمخرب اعمال می‌کند. مدل‌های هوش مصنوعی محلی یک‌بار دانلود شده و ۱۰۰٪ آفلاین کار می‌کنند.",
            "پرې کول د غیر ویجاړوونکي ماسک په توګه پلي کوي. سیمه‌ییز AI ماډلونه یو ځل ښکته کیږي او ۱۰۰٪ آفلاین کار کوي.",
            "Natijani asl rasmga zarar yetkazmaydigan niqob sifatida qoʻllaydi. Mahalliy AI modellari bir marta yuklanib 100% oflayn ishlaydi.",
            "Kesimi zyýansyz gatlak maskasy hökmünde ulanýar. Ýerli AI modelleri bir gezek ýüklenip 100% oflaýn işleýär.",
        ],
        StrKey::AiModelFast => [
            "Local AI Fast (U2-Net-P · 4.5 MB)", "ذكاء اصطناعي محلي سريع (U2-Net-P · 4.5 MB)", "IA locale rapide (U2-Net-P · 4,5 Mo)", "IA local rápida (U2-Net-P · 4.5 MB)", "Lokale KI Schnell (U2-Net-P · 4,5 MB)", "Hızlı Yerel YZ (U2-Net-P · 4.5 MB)",
            "Локальный ИИ Быстрый (U2-Net-P · 4.5 МБ)", "IA local rápida (U2-Net-P · 4.5 MB)", "IA locale veloce (U2-Net-P · 4.5 MB)", "本地 AI 快速模型 (U2-Net-P · 4.5 MB)", "स्थानीय AI तेज़ (U2-Net-P · 4.5 MB)", "مقامی AI تیز (U2-Net-P · 4.5 MB)",
            "AI Tempatan Pantas (U2-Net-P · 4.5 MB)", "AI Lokal Cepat (U2-Net-P · 4.5 MB)", "هوش مصنوعی سریع (U2-Net-P · ۴.۵ مگابایت)", "چټک سیمه‌ییز AI (U2-Net-P · 4.5 MB)", "Tezkor AI (U2-Net-P · 4.5 MB)", "Çalt Ýerli AI (U2-Net-P · 4.5 MB)",
        ],
        StrKey::AiModelPro => [
            "Local AI Pro (ORMBG-1024 · 85 MB — Trees/Hair/Portraits)", "ذكاء اصطناعي محلي احترافي (ORMBG-1024 · 85 MB — أشجار وشعر)", "IA locale Pro (ORMBG-1024 · 85 Mo)", "IA local Pro (ORMBG-1024 · 85 MB)", "Lokale KI Pro (ORMBG-1024 · 85 MB)", "Pro Yerel YZ (ORMBG-1024 · 85 MB)",
            "Локальный ИИ Про (ORMBG-1024 · 85 МБ)", "IA local Pro (ORMBG-1024 · 85 MB)", "IA locale Pro (ORMBG-1024 · 85 MB)", "本地 AI 专业高精度 (ORMBG-1024 · 85 MB)", "स्थानीय AI प्रो (ORMBG-1024 · 85 MB)", "مقامی AI پرو (ORMBG-1024 · 85 MB)",
            "AI Tempatan Pro (ORMBG-1024 · 85 MB)", "AI Lokal Pro (ORMBG-1024 · 85 MB)", "هوش مصنوعی حرفه‌ای (ORMBG-1024 · ۸۵ مگابایت)", "مسلکي سیمه‌ییز AI (ORMBG-1024 · 85 MB)", "Pro AI (ORMBG-1024 · 85 MB)", "Pro Ýerli AI (ORMBG-1024 · 85 MB)",
        ],
        StrKey::AiInstantMode => [
            "Instant Color Cutout (No Download)", "عزل لوني فوري (بدون تنزيل — للخلفيات الموحدة)", "Détourage couleur instantané", "Recorte de color instantáneo", "Sofort-Farbfreistellung", "Anında Renk Kesimi",
            "Быстрое цветовое удаление", "Recorte de cor instantâneo", "Scontorno colore istantaneo", "即时纯色抠图（免下载）", "त्वरित रंग कटआउट", "فوری رنگ علیحدگی",
            "Potongan Warna Segera", "Potongan Warna Instan", "حذف فوری رنگ یکدست", "فوري رنګ جلا کول", "Tezkor rang kesish", "Derrew reňk kesimi",
        ],
        StrKey::AiDownloadAndRun => [
            "Run Background Removal", "تشغيل إزالة الخلفية", "Lancer la suppression", "Ejecutar eliminación", "Entfernung starten", "Arka Planı Kaldır",
            "Удалить фон", "Executar remoção", "Avvia rimozione", "开始移除背景", "पृष्ठभूमि हटाएं", "پس منظر ہٹائیں",
            "Jalankan Pembuangan", "Jalankan Penghapusan", "اجرای حذف پس‌زمینه", "شالید لرې کول پیل کړئ", "Fonni olib tashlash", "Arka fony aýyrmagy başlat",
        ],
        StrKey::AiDownloading => [
            "Downloading local AI model…", "جارٍ تنزيل نموذج الذكاء الاصطناعي المحلي…", "Téléchargement du modèle IA…", "Descargando modelo de IA…", "KI-Modell wird geladen…", "Yerel YZ modeli indiriliyor…",
            "Загрузка локальной ИИ-модели…", "Baixando modelo de IA…", "Download modello IA…", "正在下载本地 AI 模型…", "स्थानीय AI मॉडल डाउनलोड हो रहा है…", "مقامی AI ماڈل ڈاؤن لوڈ ہو رہا ہے…",
            "Memuat turun model AI…", "Mengunduh model AI lokal…", "در حال دانلود مدل هوش مصنوعی…", "د AI ماډل ښکته کیږي…", "AI modeli yuklanmoqda…", "Ýerli AI modeli ýüklenýär…",
        ],
        StrKey::AiProcessing => [
            "Analyzing image with local AI…", "جارٍ تحليل الصورة بالذكاء الاصطناعي المحلي…", "Analyse de l'image par IA locale…", "Analizando imagen con IA local…", "Bild wird lokal analysiert…", "Görüntü yerel YZ ile analiz ediliyor…",
            "Анализ изображения локальным ИИ…", "Analisando imagem com IA local…", "Analisi immagine con IA locale…", "正在使用本地 AI 分析图像…", "स्थानीय AI से छवि का विश्लेषण हो रहा है…", "مقامی AI تصویر کا تجزیہ کر رہا ہے…",
            "Menganalisis imej dengan AI…", "Menganalisis gambar dengan AI lokal…", "در حال تحلیل تصویر با هوش مصنوعی…", "انځور د AI له لارې تحلیل کیږي…", "Rasm AI bilan tahlil qilinmoqda…", "Surat ýerli AI bilen seljerilýär…",
        ],
        StrKey::AiDoneMask => [
            "Background removed as editable Layer Mask", "تمت إزالة الخلفية كقناع طبقة قابل للتعديل بالفرشاة", "Arrière-plan supprimé en masque éditable", "Fondo eliminado como máscara editable", "Hintergrund als bearbeitbare Maske entfernt", "Arka plan düzenlenebilir maske olarak kaldırıldı",
            "Фон удалён в виде редактируемой маски", "Fundo removido como máscara editável", "Sfondo rimosso come maschera modificabile", "已生成可编辑图层蒙版", "पृष्ठभूमि संपादन योग्य मास्क के रूप में हटाई गई", "پس منظر قابلِ ترمیم ماسک کے طور پر ہٹا دیا گیا",
            "Latar belakang dibuang sebagai topeng", "Latar belakang dihapus sebagai masker", "پس‌زمینه به صورت ماسک قابل ویرایش حذف شد", "شالید د سمون وړ ماسک په توګه لرې شو", "Fon tahrirlanuvchi niqob sifatida olib tashlandi", "Arka fon redaktirlenýän maska hökmünde aýryldy",
        ],
        StrKey::ToolSmartSelect => [
            "AI Smart Select (Click Object)", "التحديد الذكي بالذكاء الاصطناعي (انقر على العنصر)", "Sélection intelligente IA", "Selección inteligente IA", "KI-Objektauswahl", "YZ Akıllı Seçim",
            "ИИ-выделение объекта", "Seleção inteligente IA", "Selezione intelligente IA", "AI 智能点击选择", "AI स्मार्ट ऑब्जेक्ट चयन", "AI سمارٹ انتخاب",
            "Pilihan Pintar AI", "Seleksi Cerdas AI", "انتخاب هوشمند هوش مصنوعی", "د AI ځیرکه ټاکنه", "AI aqlli tanlov", "AI akylly saýlama",
        ],
        StrKey::ToolMagicEraser => [
            "AI Magic Eraser (Remove Objects)", "الممحاة السحرية بالذكاء الاصطناعي (إزالة العناصر)", "Gomme magique IA", "Borrador mágico IA", "KI-Magieradierer", "YZ Sihirli Silgi",
            "ИИ Волшебный ластик", "Borracha mágica IA", "Gomma magica IA", "AI 魔法消除笔", "AI जादुई इरेज़र", "AI جادوئی ربڑ",
            "Pemadam Ajaib AI", "Penghapus Ajaib AI", "پاک‌کن جادویی هوش مصنوعی", "د AI جادويي پاکوونکی", "AI sehrli oʻchirgʻich", "AI jadyly bozguç",
        ],
        StrKey::AiStudioMenu => [
            "AI Studio", "استوديو الذكاء الاصطناعي", "Studio IA", "Estudio IA", "KI-Studio", "YZ Stüdyosu",
            "ИИ-студия", "Estúdio IA", "Studio IA", "AI 工作室", "AI स्टूडियो", "AI اسٹوڈیو",
            "Studio AI", "Studio AI", "استودیو هوش مصنوعی", "د AI سټوډیو", "AI Studiyasi", "AI studiýasy",
        ],
        StrKey::AiMagicEraseApply => [
            "Remove Selected", "أزل المحدد", "Supprimer la sélection", "Eliminar seleccionado", "Auswahl entfernen", "Seçileni Kaldır",
            "Удалить выделенное", "Remover selecionado", "Rimuovi selezionato", "移除选中区域", "चयनित हटाएं", "منتخب حصہ ہٹائیں",
            "Buang Pilihan", "Hapus Pilihan", "حذف بخش انتخابی", "ټاکل شوی لرې کړئ", "Tanlanganni oʻchirish", "Saýlanany aýyr",
        ],
        StrKey::AiMagicEraseClear => [
            "Cancel Mask", "إلغاء التظليل", "Annuler le tracé", "Cancelar selección", "Markierung abbrechen", "İşareti İptal Et",
            "Отменить область", "Cancelar marcação", "Annulla area", "取消涂抹", "चिह्न रद्द करें", "نشان منسوخ کریں",
            "Batal Tanda", "Batal Tanda", "لغو علامت‌گذاری", "نښه لغوه کول", "Belgilashni bekor qilish", "Belligi ýatyr",
        ],
        StrKey::AiMagicEraseHint => [
            "Paint over an object, then press Enter or click Erase", "لوّن فوق العنصر غير المرغوب ثم اضغط Enter أو «إزالة ذكية»", "Peignez l'objet puis appuyez sur Entrée", "Pinta el objeto y pulsa Enter", "Objekt übermalen, dann Enter drücken", "Nesneyi boyayın, sonra Enter'a basın",
            "Закрасьте объект и нажмите Enter", "Pinte o objeto e pressione Enter", "Dipingi l'oggetto e premi Invio", "涂抹不需要的物体，按 Enter 消除", "वस्तु पर पेंट करें और Enter दबाएं", "غیر ضروری چیز پر پینٹ کریں اور Enter دبائیں",
            "Warnakan objek kemudian tekan Enter", "Warnai objek lalu tekan Enter", "روی سوژه بکشید و Enter بزنید", "پر څیز رنګ ووهئ او Enter کېکاږئ", "Obyektni boʻyab Enter bosing", "Obýekti boýap Enter basyň",
        ],
        StrKey::AiMagicEraseDone => [
            "Object removed cleanly with local AI", "تمت إزالة العنصر وإعادة بناء الخلفية بالذكاء الاصطناعي", "Objet supprimé par IA locale", "Objeto eliminado con IA local", "Objekt lokal mit KI entfernt", "Nesne yerel YZ ile kaldırıldı",
            "Объект удалён локальным ИИ", "Objeto removido com IA local", "Oggetto rimosso con IA locale", "已通过本地 AI 消除物体", "स्थानीय AI से वस्तु हटाई गई", "مقامی AI سے چیز ہٹا دی گئی",
            "Objek dibuang dengan AI tempatan", "Objek dihapus dengan AI lokal", "سوژه با هوش مصنوعی محلی حذف شد", "څیز د AI له لارې لرې شو", "Obyekt mahalliy AI bilan olib tashlandi", "Obýekt ýerli AI bilen aýryldy",
        ],
        StrKey::AiUpscaleTitle => [
            "AI Super-Resolution Upscale", "التكبير الفائق بالذكاء الاصطناعي", "Agrandissement IA", "Ampliación IA", "KI-Hochskalierung", "YZ Süper Çözünürlük",
            "ИИ-увеличение разрешения", "Ampliação IA", "Ingrandimento IA", "AI 超分辨率放大", "AI सुपर-रिज़ॉल्यूशन", "AI سپر ریزولیوشن",
            "Skala Super AI", "Resolusi Super AI", "بزرگ‌نمایی هوشمند (AI)", "د AI لوړ کیفیت غټول", "AI Super-kattalashtirish", "AI ýokary durulykda ulaltmak",
        ],
        StrKey::AiUpscaleDesc => [
            "Enlarge and sharpen your image 2× or 4× offline with Real-ESRGAN.", "كبّر الصورة وحسّن حدّتها وتفاصيلها بمقدار 2× أو 4× محلياً بدون إنترنت باستخدام Real-ESRGAN.", "Agrandissez et affinez l'image 2× ou 4× hors ligne avec Real-ESRGAN.", "Amplía y mejora la nitidez 2× o 4× sin conexión con Real-ESRGAN.", "Vergrößert und schärft das Bild 2× oder 4× offline mit Real-ESRGAN.", "Real-ESRGAN ile görüntüyü çevrimdışı 2× veya 4× büyütün ve netleştirin.",
            "Увеличьте и улучшите чёткость в 2× или 4× локально с Real-ESRGAN.", "Amplie e melhore a nitidez 2× ou 4× offline com Real-ESRGAN.", "Ingrandisci e migliora la nitidezza 2× o 4× offline con Real-ESRGAN.", "使用 Real-ESRGAN 离线将图像智能放大并锐化 2× 或 4×。", "Real-ESRGAN से छवि को ऑफ़लाइन 2× या 4× बड़ा और स्पष्ट करें।", "Real-ESRGAN سے تصویر کو آف لائن 2× یا 4× بڑا اور واضح کریں۔",
            "Besarkan dan tajamkan imej 2× atau 4× luar talian dengan Real-ESRGAN.", "Perbesar dan pertajam gambar 2× atau 4× offline dengan Real-ESRGAN.", "تصویر را با Real-ESRGAN به‌صورت آفلاین ۲× یا ۴× بزرگ و شفاف کنید.", "انځور په Real-ESRGAN سره آفلاین ۲× یا ۴× لوی او روښانه کړئ.", "Rasmni Real-ESRGAN bilan oflayn 2× yoki 4× kattalashtiring.", "Suraty Real-ESRGAN bilen oflaýn 2× ýa-da 4× ulaldyň.",
        ],
        StrKey::AiUpscale2x => [
            "2× Crisp HD Upscale", "تكبير 2× عالي الدقة", "Agrandissement 2×", "Ampliación 2×", "2× Hochskalierung", "2× Net Büyütme",
            "Увеличение 2×", "Ampliação 2×", "Ingrandimento 2×", "2× 高清放大", "2× एचडी अपस्केल", "2× واضح تکبیر",
            "Skala 2× HD", "Perbesar 2× HD", "بزرگ‌نمایی ۲× باکیفیت", "۲× لوړ کیفیت", "2× aniq kattalashtirish", "2× dury ulaltmak",
        ],
        StrKey::AiUpscale4x => [
            "4× Ultra Super-Resolution", "تكبير 4× فائق التفاصيل", "Agrandissement 4× Ultra", "Ampliación 4× Ultra", "4× Ultra-Auflösung", "4× Süper Çözünürlük",
            "Увеличение 4× Ультра", "Ampliação 4× Ultra", "Ingrandimento 4× Ultra", "4× 超高清放大", "4× अल्ट्रा अपस्केल", "4× الٹرا سپر ریزولیوشن",
            "Skala 4× Ultra", "Perbesar 4× Ultra", "بزرگ‌نمایی ۴× فوق‌العاده", "۴× خورا لوړ کیفیت", "4× ultra kattalashtirish", "4× ultra ulaltmak",
        ],
        StrKey::AiUpscaleDone => [
            "Image upscaled with local AI", "تم تكبير الصورة وتحسين وضوحها بنجاح", "Image agrandie par IA locale", "Imagen ampliada con IA local", "Bild mit KI hochskaliert", "Görüntü yerel YZ ile büyütüldü",
            "Изображение увеличено с помощью ИИ", "Imagem ampliada com IA local", "Immagine ingrandita con IA locale", "AI 超分辨率放大完成", "स्थानीय AI से छवि बड़ी की गई", "مقامی AI سے تصویر بڑی کر دی گئی",
            "Imej diskala dengan AI tempatan", "Gambar diperbesar dengan AI lokal", "تصویر با هوش مصنوعی بزرگ شد", "انځور په AI سره لوی شو", "Rasm AI bilan kattalashtirildi", "Surat AI bilen ulaldyldy",
        ],
        StrKey::AiBokehTitle => [
            "AI Portrait Lens Bokeh", "ضبابية العدسة بالعمق (البوكيه)", "Flou d'objectif IA (Bokeh)", "Desenfoque de lente IA (Bokeh)", "KI-Tiefenunschärfe (Bokeh)", "YZ Derinlik Bulanıklığı (Bokeh)",
            "ИИ-боке по карте глубины", "Desfoque de lente IA (Bokeh)", "Sfocatura lente IA (Bokeh)", "AI 景深人像虚化", "AI पोर्ट्रेट लेंस बोकेह", "AI پورٹریٹ لینس بوکے",
            "Bokeh Lensa AI", "Bokeh Lensa AI", "بوکه عمق میدان هوشمند", "د AI ژوروالي بوکې", "AI chuqurlik bokesi", "AI çuňluk bokesi",
        ],
        StrKey::AiBokehDesc => [
            "Adjust focus depth and aperture blur using the 3D AI depth map.", "اضبط نقطة التركيز وقوة عزل الخلفية اعتماداً على خريطة العمق ثلاثية الأبعاد.", "Ajustez la mise au point et le flou via la carte de profondeur 3D.", "Ajusta el enfoque y desenfoque usando el mapa de profundidad 3D.", "Fokustiefe und Unschärfe anhand der 3D-Tiefenkarte anpassen.", "3B derinlik haritasıyla odak ve bulanıklığı ayarlayın.",
            "Настройте глубину фокуса и размытие по 3D-карте глубины.", "Ajuste o foco e o desfoque usando o mapa de profundidade 3D.", "Regola messa a fuoco e sfocatura con la mappa di profondità 3D.", "基于 3D AI 深度图实时调整对焦距离与虚化强度。", "3D AI गहराई मानचित्र से फ़ोकस और धुंधलापन समायोजित करें।", "3D AI گہرائی نقشے سے فوکس اور دھندلا پن ترتیب دیں۔",
            "Laraskan fokus dan kabur dengan peta kedalaman 3D AI.", "Sesuaikan fokus dan blur menggunakan peta kedalaman 3D AI.", "فوکوس و محوشدگی پس‌زمینه را با نقشه عمق سه‌بعدی تنظیم کنید.", "د 3D ژوروالي نقشې سره تمرکز او تتوالی تنظیم کړئ.", "3D chuqurlik xaritasi bilan fokus va xiralikni sozlang.", "3D çuňluk kartasy bilen fokusy we bulaşyklygy sazlaň.",
        ],
        StrKey::AiFocusDepth => [
            "Focus Depth", "عمق التركيز", "Profondeur de mise au point", "Profundidad de enfoque", "Fokustiefe", "Odak Derinliği",
            "Глубина фокуса", "Profundidade de foco", "Profondità fuoco", "对焦深度", "फ़ोकस गहराई", "فوکس گہرائی",
            "Kedalaman Fokus", "Kedalaman Fokus", "عمق فوکوس", "د تمرکز ژوروالی", "Fokus chuqurligi", "Fokus çuňlugy",
        ],
        StrKey::AiFocusRange => [
            "Sharp Zone", "نطاق الحدة", "Zone nette", "Zona nítida", "Schärfebereich", "Netlik Alanı",
            "Зона резкости", "Zona nítida", "Zona nitida", "清晰范围", "स्पष्ट क्षेत्र", "واضح دائرہ",
            "Zon Tajam", "Zona Tajam", "محدوده وضوح", "د وضاحت ساحه", "Aniqlik zonasi", "Dury zolak",
        ],
        StrKey::AiBlurIntensity => [
            "Bokeh Blur", "شدة البوكيه", "Intensité Bokeh", "Intensidad Bokeh", "Bokeh-Stärke", "Bokeh Şiddeti",
            "Сила боке", "Intensidade Bokeh", "Intensità Bokeh", "虚化强度", "बोकेह तीव्रता", "بوکے شدت",
            "Keamatan Bokeh", "Intensitas Bokeh", "شدت بوکه", "د بوکې شدت", "Boke kuchi", "Boke güýji",
        ],
        StrKey::AiBokehDone => [
            "Portrait depth bokeh applied", "تم تطبيق ضبابية العدسة بالعمق بنجاح", "Flou Bokeh appliqué", "Desenfoque Bokeh aplicado", "Tiefen-Bokeh angewendet", "Derinlik bokeh uygulandı",
            "Эффект боке применён", "Bokeh aplicado", "Bokeh applicato", "已应用景深虚化", "बोकेह लागू किया गया", "بوکے لاگو کر دیا گیا",
            "Bokeh kedalaman digunakan", "Bokeh kedalaman diterapkan", "بوکه عمق میدان اعمال شد", "د ژوروالي بوکې پلي شوه", "Chuqurlik bokesi qoʻllandi", "Çuňluk bokesi ulanyldy",
        ],
        StrKey::AiSmartSelectHint => [
            "Left-click an object to select • Shift+Click add • Right-click exclude", "انقر يساراً على أي عنصر لتحديده • Shift+نقر للإضافة • نقر يمين للاستبعاد", "Clic gauche pour sélectionner • Shift+clic ajouter • Clic droit exclure", "Clic izquierdo selecciona • Shift+clic añade • Clic derecho excluye", "Linksklick wählt Objekt • Shift+Klick hinzufügen • Rechtsklick ausschließen", "Sol tık seçer • Shift+Tık ekler • Sağ tık çıkarır",
            "ЛКМ — выбрать объект • Shift+ЛКМ — добавить • ПКМ — исключить", "Clique esq. seleciona • Shift+clique adiciona • Clique dir. exclui", "Clic sx seleziona • Shift+clic aggiungi • Clic dx escludi", "左键点击选中物体 • Shift+点击添加 • 右键排除", "वस्तु चुनने को बायाँ क्लिक • Shift+क्लिक जोड़ें • दायाँ क्लिक हटाएं", "منتخب کرنے کو بایاں کلک • Shift+کلک شامل • دایاں کلک خارج",
            "Klik kiri pilih objek • Shift+Klik tambah • Klik kanan kecualikan", "Klik kiri pilih objek • Shift+Klik tambah • Klik kanan kecualikan", "کلیک چپ برای انتخاب • Shift+کلیک افزودن • کلیک راست حذف", "کیڼ کلیک ټاکنه • Shift+کلیک زیاتول • ښی کلیک ایستل", "Chap tugma — tanlash • Shift+bosish — qoʻshish • Oʻng tugma — chiqarish", "Çep basmak saýlar • Shift+basmak goşar • Sag basmak aýyrar",
        ],
        StrKey::AiSmartSelectDone => [
            "Object selected with local AI", "تم تحديد العنصر بنقرة ذكية", "Objet sélectionné par IA", "Objeto seleccionado con IA", "Objekt per KI ausgewählt", "Nesne YZ ile seçildi",
            "Объект выделен с помощью ИИ", "Objeto selecionado com IA", "Oggetto selezionato con IA", "AI 智能选中完成", "AI से वस्तु चयनित", "AI سے چیز منتخب ہو گئی",
            "Objek dipilih dengan AI", "Objek dipilih dengan AI", "سوژه با هوش مصنوعی انتخاب شد", "څیز د AI له لارې وټاکل شو", "Obyekt AI bilan tanlandi", "Obýekt AI bilen saýlandy",
        ],
        StrKey::AiComputingDepth => [
            "Computing 3D depth map with local AI…", "جارٍ حساب خريطة العمق ثلاثية الأبعاد بالذكاء الاصطناعي…", "Calcul de la carte de profondeur 3D…", "Calculando mapa de profundidad 3D…", "3D-Tiefenkarte wird berechnet…", "3B derinlik haritası hesaplanıyor…",
            "Вычисление 3D-карты глубины…", "Calculando mapa de profundidade 3D…", "Calcolo mappa di profondità 3D…", "正在计算 3D 深度图…", "3D गहराई मानचित्र की गणना हो रही है…", "3D گہرائی نقشہ تیار ہو رہا ہے…",
            "Mengira peta kedalaman 3D…", "Menghitung peta kedalaman 3D…", "در حال محاسبه نقشه عمق سه‌بعدی…", "د 3D ژوروالي نقشه محاسبه کیږي…", "3D chuqurlik xaritasi hisoblanmoqda…", "3D çuňluk kartasy hasaplanýar…",
        ],
        StrKey::AiEncodingImage => [
            "Analyzing image objects with MobileSAM…", "جارٍ تحليل عناصر الصورة للتحديد الذكي…", "Analyse des objets de l'image…", "Analizando objetos de la imagen…", "Bildobjekte werden analysiert…", "Görüntü nesneleri analiz ediliyor…",
            "Анализ объектов изображения…", "Analisando objetos da imagem…", "Analisi degli oggetti dell'immagine…", "正在使用 MobileSAM 分析画面物体…", "MobileSAM से वस्तुओं का विश्लेषण हो रहा है…", "تصویر کی اشیاء کا تجزیہ ہو رہا ہے…",
            "Menganalisis objek imej…", "Menganalisis objek gambar…", "در حال تحلیل سوژه‌های تصویر…", "د انځور څیزونه تحلیل کیږي…", "Rasm obyektlari tahlil qilinmoqda…", "Suratdaky obýektler seljerilýär…",
        ],
        StrKey::MenuFile => [
            "File", "ملف", "Fichier", "Archivo", "Datei", "Dosya",
            "Файл", "Arquivo", "File", "文件", "फ़ाइल", "فائل",
            "Fail", "Berkas", "پرونده", "دوتنه", "Fayl", "Faýl",
        ],
        StrKey::MenuEdit => [
            "Edit", "تحرير", "Édition", "Editar", "Bearbeiten", "Düzenle",
            "Правка", "Editar", "Modifica", "编辑", "संपादित करें", "ترمیم",
            "Sunting", "Sunting", "ویرایش", "سمون", "Tahrirlash", "Redaktirlemek",
        ],
        StrKey::MenuImage => [
            "Image", "صورة", "Image", "Imagen", "Bild", "Görüntü",
            "Изображение", "Imagem", "Immagine", "图像", "छवि", "تصویر",
            "Imej", "Gambar", "تصویر", "انځور", "Rasm", "Surat",
        ],
        StrKey::MenuLayer => [
            "Layer", "طبقة", "Calque", "Capa", "Ebene", "Katman",
            "Слой", "Camada", "Livello", "图层", "परत", "پرت",
            "Lapisan", "Lapisan", "لایه", "طبقه", "Qatlam", "Gatlak",
        ],
        StrKey::MenuFilters => [
            "Filters", "فلاتر", "Filtres", "Filtros", "Filter", "Filtreler",
            "Фильтры", "Filtros", "Filtri", "滤镜", "फ़िल्टर", "فلٹرز",
            "Penapis", "Filter", "فیلترها", "فلټرونه", "Filtrlar", "Süzgüçler",
        ],
        StrKey::SaveProject => [
            "Save Project (.ora)", "حفظ المشروع (.ora)", "Enregistrer le projet (.ora)", "Guardar proyecto (.ora)", "Projekt speichern (.ora)", "Projeyi Kaydet (.ora)",
            "Сохранить проект (.ora)", "Salvar projeto (.ora)", "Salva progetto (.ora)", "保存工程 (.ora)", "प्रोजेक्ट सहेजें (.ora)", "پروجیکٹ محفوظ کریں (.ora)",
            "Simpan Projek (.ora)", "Simpan Proyek (.ora)", "ذخیره پروژه (.ora)", "پروژه خوندي کول (.ora)", "Loyihani saqlash (.ora)", "Taslamany ýatda sakla (.ora)",
        ],
        StrKey::ExportImage => [
            "Export Image…", "تصدير صورة…", "Exporter l'image…", "Exportar imagen…", "Bild exportieren…", "Görüntüyü Dışa Aktar…",
            "Экспортировать изображение…", "Exportar imagem…", "Esporta immagine…", "导出图像…", "छवि निर्यात करें…", "تصویر برآمد کریں…",
            "Eksport Imej…", "Ekspor Gambar…", "خروجی گرفتن تصویر…", "انځور صادرول…", "Rasmni eksport qilish…", "Suraty eksport et…",
        ],
        StrKey::ExportFormat => [
            "Format", "الصيغة", "Format", "Formato", "Format", "Biçim",
            "Формат", "Formato", "Formato", "格式", "फ़ॉर्मेट", "فارمیٹ",
            "Format", "Format", "فرمت", "بڼه", "Format", "Format",
        ],
        StrKey::ExportQuality => [
            "Quality", "الجودة", "Qualité", "Calidad", "Qualität", "Kalite",
            "Качество", "Qualidade", "Qualità", "画质", "गुणवत्ता", "معیار",
            "Kualiti", "Kualitas", "کیفیت", "کیفیت", "Sifat", "Hil",
        ],
        StrKey::ExportScale => [
            "Scale / Resolution", "الدقة والحجم", "Échelle / Résolution", "Escala / Resolución", "Skalierung / Auflösung", "Ölçek / Çözünürlük",
            "Масштаб / Разрешение", "Escala / Resolução", "Scala / Risoluzione", "缩放与分辨率", "स्केल / रिज़ॉल्यूशन", "پیمانہ / ریزولیوشن",
            "Skala / Resolusi", "Skala / Resolusi", "مقیاس / وضوح", "کچه / وضاحت", "Masshtab / Oʻlcham", "Ölçeg / Durulyk",
        ],
        StrKey::EstimatedSize => [
            "Estimated file size", "الحجم التقريبي للملف", "Taille estimée", "Tamaño estimado", "Geschätzte Dateigröße", "Tahmini dosya boyutu",
            "Примерный размер файла", "Tamanho estimado", "Dimensione stimata", "预计文件大小", "अनुमानित फ़ाइल आकार", "متوقع فائل سائز",
            "Anggaran saiz fail", "Perkiraan ukuran berkas", "حجم تقریبی فایل", "د فایل اټکلي کچه", "Taxminiy fayl hajmi", "Takmyny faýl ölçegi",
        ],
        StrKey::EditableProjectOra => [
            "Editable Project (.ora — keeps all layers & masks)", "ملف مشروع قابل للتعديل (.ora — يحفظ جميع الطبقات والأقنعة)", "Projet éditable (.ora — conserve calques et masques)", "Proyecto editable (.ora — conserva capas y máscaras)", "Bearbeitbares Projekt (.ora — mit Ebenen & Masken)", "Düzenlenebilir Proje (.ora — tüm katmanlar ve maskeler)",
            "Редактируемый проект (.ora — все слои и маски)", "Projeto editável (.ora — mantém camadas e máscaras)", "Progetto modificabile (.ora — mantiene livelli e maschere)", "可编辑工程 (.ora — 保留所有图层与蒙版)", "संपादन योग्य प्रोजेक्ट (.ora — सभी परतें सुरक्षित)", "قابلِ ترمیم پروجیکٹ (.ora — تمام پرتیں محفوظ)",
            "Projek Boleh Sunting (.ora — kekal semua lapisan)", "Proyek Dapat Diedit (.ora — simpan semua lapisan)", "پروژه قابل ویرایش (.ora — حفظ تمام لایه‌ها و ماسک‌ها)", "د سمون وړ پروژه (.ora — ټولې طبقې ساتي)", "Tahrirlanuvchi loyiha (.ora — barcha qatlamlar)", "Redaktirlenýän taslama (.ora — ähli gatlaklar)",
        ],
        StrKey::TransformLayer => [
            "Transform Layer (Ctrl+T)", "تحويل الطبقة (Ctrl+T)", "Transformer le calque (Ctrl+T)", "Transformar capa (Ctrl+T)", "Ebene transformieren (Ctrl+T)", "Katmanı Dönüştür (Ctrl+T)",
            "Трансформировать слой (Ctrl+T)", "Transformar camada (Ctrl+T)", "Trasforma livello (Ctrl+T)", "变换图层 (Ctrl+T)", "परत रूपांतरित करें (Ctrl+T)", "پرت تبدیل کریں (Ctrl+T)",
            "Ubah Bentuk Lapisan (Ctrl+T)", "Transformasi Lapisan (Ctrl+T)", "تغییر اندازه و چرخش لایه (Ctrl+T)", "طبقه بدلول (Ctrl+T)", "Qatlamni oʻzgartirish (Ctrl+T)", "Gatlagy üýtgetmek (Ctrl+T)",
        ],
        StrKey::ScalePercent => [
            "Scale (%)", "المقياس (%)", "Échelle (%)", "Escala (%)", "Skalierung (%)", "Ölçek (%)",
            "Масштаб (%)", "Escala (%)", "Scala (%)", "缩放 (%)", "स्केल (%)", "پیمانہ (%)",
            "Skala (%)", "Skala (%)", "مقیاس (%)", "کچه (%)", "Masshtab (%)", "Ölçeg (%)",
        ],
        StrKey::RotationDeg => [
            "Rotation (°)", "التدوير (°)", "Rotation (°)", "Rotación (°)", "Drehung (°)", "Döndürme (°)",
            "Поворот (°)", "Rotação (°)", "Rotazione (°)", "旋转 (°)", "घुमाव (°)", "گھماؤ (°)",
            "Putaran (°)", "Rotasi (°)", "چرخش (°)", "څرخول (°)", "Aylantirish (°)", "Aýlamak (°)",
        ],
        StrKey::CloseTab => [
            "Close Tab", "إغلاق اللسان", "Fermer l'onglet", "Cerrar pestaña", "Tab schließen", "Sekmeyi Kapat",
            "Закрыть вкладку", "Fechar aba", "Chiudi scheda", "关闭标签页", "टैब बंद करें", "ٹیب بند کریں",
            "Tutup Tab", "Tutup Tab", "بستن زبانه", "ټب بندول", "Varaqni yopish", "Bölümi ýap",
        ],
        StrKey::MenuAi => [
            "AI", "الذكاء الاصطناعي", "IA", "IA", "KI", "Yapay Zekâ",
            "ИИ", "IA", "IA", "AI 智能", "AI", "مصنوعی ذہانت",
            "AI", "AI", "هوش مصنوعی", "ځیرکتیا (AI)", "AI", "AI",
        ],
        StrKey::Print => [
            "Print…", "طباعة…", "Imprimer…", "Imprimir…", "Drucken…", "Yazdır…",
            "Печать…", "Imprimir…", "Stampa…", "打印…", "प्रिंट करें…", "پرنٹ کریں…",
            "Cetak…", "Cetak…", "چاپ…", "چاپول…", "Chop etish…", "Çap et…",
        ],
        StrKey::PrintLayoutTab => [
            "Image Layout", "تخطيط الصورة", "Mise en page", "Diseño de imagen", "Bildlayout", "Görüntü Düzeni",
            "Макет изображения", "Layout da imagem", "Layout immagine", "图像布局", "छवि लेआउट", "تصویر کی ترتیب",
            "Susun Atur Imej", "Tata Letak Gambar", "چیدمان تصویر", "د انځور جوړښت", "Rasm joylashuvi", "Surat ýerleşişi",
        ],
        StrKey::PrintScaleMode => [
            "Scaling", "التحجيم", "Mise à l'échelle", "Escala", "Skalierung", "Ölçekleme",
            "Масштабирование", "Escala", "Scala", "缩放模式", "स्केलिंग", "پیمانہ",
            "Penskalaan", "Penskalaan", "مقیاس‌بندی", "کچه تنظیمول", "Masshtablash", "Ölçeglemek",
        ],
        StrKey::PrintFitPage => [
            "Fit to Page", "ملاءمة للصفحة", "Ajuster à la page", "Ajustar a la página", "An Seite anpassen", "Sayfaya Sığdır",
            "По размеру страницы", "Ajustar à página", "Adatta alla pagina", "适应页面", "पृष्ठ में फ़िट करें", "صفحے کے مطابق",
            "Muat ke Halaman", "Sesuaikan Halaman", "تطبیق با صفحه", "له پاڼې سره برابرول", "Sahifaga moslash", "Sahypa sygdyrmak",
        ],
        StrKey::PrintFillPage => [
            "Fill Page (Crop Edges)", "ملء الصفحة بالكامل", "Remplir la page", "Rellenar página", "Seite ausfüllen", "Sayfayı Doldur",
            "Заполнить страницу", "Preencher página", "Riempi pagina", "填满页面", "पृष्ठ भरें", "پورا صفحہ بھریں",
            "Penuhkan Halaman", "Penuhi Halaman", "پر کردن صفحه", "پاڼه ډکول", "Sahifani toʻldirish", "Sahypany doldurmak",
        ],
        StrKey::PrintOriginalSize => [
            "Original Size (100%)", "الحجم الأصلي (100%)", "Taille réelle (100%)", "Tamaño original (100%)", "Originalgröße (100%)", "Orijinal Boyut (%100)",
            "Исходный размер (100%)", "Tamanho original (100%)", "Dimensioni originali (100%)", "原始尺寸 (100%)", "मूल आकार (100%)", "اصل سائز (100%)",
            "Saiz Asal (100%)", "Ukuran Asli (100%)", "اندازه اصلی (۱۰۰٪)", "اصلي کچه (۱۰۰٪)", "Asl oʻlcham (100%)", "Asyl ölçeg (100%)",
        ],
        StrKey::PrintCenterPage => [
            "Center image on page", "توسيط الصورة في الصفحة", "Centrer l'image", "Centrar imagen", "Bild zentrieren", "Görüntüyü ortala",
            "Центрировать на странице", "Centralizar imagem", "Centra immagine", "居中打印", "पृष्ठ के केंद्र में रखें", "صفحے کے درمیان رکھیں",
            "Tengahkan imej", "Tengahkan gambar", "وسط‌چین کردن تصویر", "انځور په منځ کې ایښودل", "Rasmni markazlashtirish", "Suraty ortalaşdyrmak",
        ],
        StrKey::PrintDone => [
            "Sent to printer", "تم الإرسال إلى الطابعة", "Envoyé à l'imprimante", "Enviado a la impresora", "An Drucker gesendet", "Yazıcıya gönderildi",
            "Отправлено на печать", "Enviado para impressora", "Inviato alla stampante", "已发送至打印机", "प्रिंटर पर भेजा गया", "پرنٹر کو بھیج دیا گیا",
            "Dihantar ke pencetak", "Dikirim ke pencetak", "به چاپگر ارسال شد", "چاپګر ته واستول شو", "Printerga yuborildi", "Çap enjamyna iberildi",
        ],
        StrKey::PdfDocument => [
            "PDF Document (.pdf)", "مستند PDF للطباعة والمشاركة (.pdf)", "Document PDF (.pdf)", "Documento PDF (.pdf)", "PDF-Dokument (.pdf)", "PDF Belgesi (.pdf)",
            "Документ PDF (.pdf)", "Documento PDF (.pdf)", "Documento PDF (.pdf)", "PDF 文档 (.pdf)", "PDF दस्तावेज़ (.pdf)", "PDF دستاویز (.pdf)",
            "Dokumen PDF (.pdf)", "Dokumen PDF (.pdf)", "سند PDF (.pdf)", "د PDF سند (.pdf)", "PDF hujjat (.pdf)", "PDF resminama (.pdf)",
        ],
        StrKey::SvgDocument => [
            "SVG Scalable Image (.svg)", "صورة SVG متجهية التغليف (.svg)", "Image SVG (.svg)", "Imagen SVG (.svg)", "SVG-Grafik (.svg)", "SVG Görüntüsü (.svg)",
            "Изображение SVG (.svg)", "Imagem SVG (.svg)", "Immagine SVG (.svg)", "SVG 图像 (.svg)", "SVG छवि (.svg)", "SVG تصویر (.svg)",
            "Imej SVG (.svg)", "Gambar SVG (.svg)", "تصویر SVG (.svg)", "د SVG انځور (.svg)", "SVG rasm (.svg)", "SVG surat (.svg)",
        ],
        StrKey::ConfirmDeleteLayerTitle => [
            "Delete Layer?", "حذف الطبقة؟", "Supprimer le calque ?", "¿Eliminar capa?", "Ebene löschen?", "Katman silinsin mi?",
            "Удалить слой?", "Excluir camada?", "Eliminare il livello?", "删除图层？", "परत हटाएं?", "پرت حذف کریں؟",
            "Padam Lapisan?", "Hapus Lapisan?", "حذف لایه؟", "طبقه ړنګه شي؟", "Qatlamni oʻchirasizmi?", "Gatlagy pozmalymy?",
        ],
        StrKey::ConfirmDeleteLayerBody => [
            "Are you sure you want to remove the selected layer? You can still undo with Ctrl+Z.", "هل أنت متأكد من حذف الطبقة المحددة؟ يمكنك دائماً التراجع عبر Ctrl+Z.", "Voulez-vous vraiment supprimer le calque sélectionné ? Vous pourrez annuler avec Ctrl+Z.", "¿Seguro que deseas eliminar la capa seleccionada? Podrás deshacer con Ctrl+Z.", "Möchten Sie die ausgewählte Ebene wirklich löschen? Sie können dies mit Strg+Z rückgängig machen.", "Seçili katmanı silmek istediğinizden emin misiniz? Ctrl+Z ile geri alabilirsiniz.",
            "Вы уверены, что хотите удалить выбранный слой? Действие можно отменить (Ctrl+Z).", "Tem certeza que deseja excluir a camada selecionada? Você pode desfazer com Ctrl+Z.", "Sei sicuro di voler eliminare il livello selezionato? Puoi annullare con Ctrl+Z.", "确定要删除所选图层吗？之后仍可使用 Ctrl+Z 撤销。", "क्या आप चयनित परत हटाना चाहते हैं? आप Ctrl+Z से पूर्ववत कर सकते हैं।", "کیا آپ واقعی منتخب پرت حذف کرنا چاہتے ہیں؟ آپ Ctrl+Z سے واپس لا سکتے ہیں۔",
            "Adakah anda pasti mahu memadam lapisan ini? Anda boleh buat asal dengan Ctrl+Z.", "Yakin ingin menghapus lapisan yang dipilih? Anda masih dapat membatalkan dengan Ctrl+Z.", "آیا مطمئن هستید که می‌خواهید لایه انتخابی را حذف کنید؟ با Ctrl+Z قابل بازگشت است.", "آیا ډاډه یاست چې دا طبقه ړنګوئ؟ په Ctrl+Z سره بیرته راګرځولی شئ.", "Tanlangan qatlamni oʻchirmoqchimisiz? Ctrl+Z bilan bekor qilishingiz mumkin.", "Saýlanan gatlagy pozmak isleýärsiňizmi? Ctrl+Z bilen yzyna gaýtaryp bilersiňiz.",
        ],
        StrKey::TextLayerPrefix => [
            "Text", "نص", "Texte", "Texto", "Text", "Metin",
            "Текст", "Texto", "Testo", "文本", "पाठ", "متن",
            "Teks", "Teks", "متن", "متن", "Matn", "Tekst",
        ],        StrKey::MenuSelect => [
            "Select", "تحديد", "Sélection", "Selección", "Auswahl", "Seçim",
            "Выделение", "Seleção", "Selezione", "选择", "चयन", "انتخاب",
            "Pilih", "Pilih", "انتخاب", "ټاکنه", "Tanlash", "Saýlamak",
        ],
        StrKey::InspectorAi => [
            "AI", "الذكاء", "IA", "IA", "KI", "YZ",
            "ИИ", "IA", "IA", "智能", "एआई", "مصنوعی ذہانت",
            "AI", "AI", "هوش مصنوعی", "ځیرکتیا", "SI", "EA",
        ],
        StrKey::ResetAll => [
            "Reset", "إعادة ضبط", "Réinitialiser", "Restablecer", "Zurücksetzen", "Sıfırla",
            "Сбросить", "Repor", "Ripristina", "重置", "रीसेट", "ری سیٹ",
            "Set semula", "Atur ulang", "بازنشانی", "بیا تنظیم", "Tiklash", "Nollamak",
        ],
        StrKey::LayerOpacity => [
            "Layer Opacity", "عتامة الطبقة", "Opacité du calque", "Opacidad de capa", "Ebenendeckkraft", "Katman Opaklığı",
            "Непрозрачность слоя", "Opacidade da camada", "Opacità livello", "图层不透明度", "परत अपारदर्शिता", "پرت کی شفافیت",
            "Kelegapan Lapisan", "Opasitas Lapisan", "شفافیت لایه", "د طبقې روڼتیا", "Qatlam shaffofligi", "Gatlak durylygy",
        ],
        StrKey::LayerTagAdj => [
            "Adjust", "تعديل", "Réglage", "Ajuste", "Anpassung", "Ayar",
            "Коррекция", "Ajuste", "Regol.", "调整", "समायोजन", "ترمیم",
            "Laras", "Sesuai", "تنظیم", "سمون", "Sozlama", "Sazlama",
        ],
        StrKey::LayerTagMask => [
            "Mask", "قناع", "Masque", "Máscara", "Maske", "Maske",
            "Маска", "Máscara", "Maschera", "蒙版", "मास्क", "ماسک",
            "Topeng", "Masker", "ماسک", "ماسک", "Niqob", "Maska",
        ],
        StrKey::LayerTagLocked => [
            "Locked", "مقفلة", "Verrouillé", "Bloqueada", "Gesperrt", "Kilitli",
            "Заблокирован", "Bloqueada", "Bloccato", "已锁定", "लॉक", "مقفل",
            "Dikunci", "Terkunci", "قفل‌شده", "قلف", "Qulflangan", "Gulplanan",
        ],
        StrKey::MoreOptions => [
            "More", "المزيد", "Plus", "Más", "Mehr", "Daha fazla",
            "Ещё", "Mais", "Altro", "更多", "अधिक", "مزید",
            "Lagi", "Lainnya", "بیشتر", "نور", "Koʻproq", "Has köp",
        ],
        StrKey::AiLocalNote => [
            "Runs on your device. Models download once.", "تعمل على جهازك. يُنزَّل النموذج مرة واحدة.", "Fonctionne sur votre appareil. Modèle téléchargé une fois.", "Funciona en tu dispositivo. El modelo se descarga una vez.", "Läuft lokal auf dem Gerät. Modelle werden einmal geladen.", "Cihazınızda çalışır. Modeller bir kez indirilir.",
            "Работает на устройстве. Модель загружается один раз.", "Executa no dispositivo. Modelos transferidos uma vez.", "Funziona sul dispositivo. I modelli si scaricano una volta.", "在您的设备上运行，模型仅需下载一次。", "आपके डिवाइस पर चलता है। मॉडल एक बार डाउनलोड होते हैं।", "آپ کے آلے پر چلتا ہے۔ ماڈل ایک بار ڈاؤن لوڈ ہوتا ہے۔",
            "Berjalan di peranti anda. Model dimuat turun sekali.", "Berjalan di perangkat Anda. Model diunduh sekali.", "روی دستگاه شما اجرا می‌شود. مدل فقط یک بار دانلود می‌شود.", "ستاسو پر وسیله کار کوي. ماډل یو ځل ډاونلوډ کېږي.", "Qurilmangizda ishlaydi. Modellar bir marta yuklanadi.", "Enjamyňyzda işleýär. Modeller bir gezek göçürilýär.",
        ],
        StrKey::AiStart => [
            "Start", "ابدأ", "Démarrer", "Iniciar", "Starten", "Başlat",
            "Начать", "Iniciar", "Avvia", "开始", "शुरू करें", "شروع کریں",
            "Mula", "Mulai", "شروع", "پیل", "Boshlash", "Başlatmak",
        ],
        StrKey::AiRun => [
            "Run", "تشغيل", "Exécuter", "Ejecutar", "Ausführen", "Çalıştır",
            "Запустить", "Executar", "Esegui", "运行", "चलाएँ", "چلائیں",
            "Jalankan", "Jalankan", "اجرا", "چالان", "Ishga tushirish", "Işletmek",
        ],
        StrKey::AiAdjust => [
            "Adjust", "ضبط", "Régler", "Ajustar", "Anpassen", "Ayarla",
            "Настроить", "Ajustar", "Regola", "调节", "समायोजित करें", "ترتیب دیں",
            "Laras", "Atur", "تنظیم", "سمول", "Sozlash", "Sazlamak",
        ],
        StrKey::AiUpscaleVerb => [
            "Upscale", "تكبير", "Agrandir", "Ampliar", "Vergrößern", "Büyüt",
            "Увеличить", "Ampliar", "Ingrandisci", "放大", "बड़ा करें", "بڑا کریں",
            "Besarkan", "Perbesar", "بزرگ‌نمایی", "لویول", "Kattalashtirish", "Ulaltmak",
        ],
        StrKey::RenameLayer => [
            "Rename Layer", "إعادة تسمية الطبقة", "Renommer le calque", "Renombrar capa", "Ebene umbenennen", "Katmanı Yeniden Adlandır",
            "Переименовать слой", "Renomear camada", "Rinomina livello", "重命名图层", "परत का नाम बदलें", "پرت کا نام بدلیں",
            "Namakan Semula Lapisan", "Ubah Nama Lapisan", "تغییر نام لایه", "د طبقې نوم بدلول", "Qatlam nomini oʻzgartirish", "Gatlagyň adyny üýtgetmek",
        ],
        StrKey::BlendDisabledAdjHint => [
            "Blend mode does not apply to adjustment layers", "وضع المزج لا ينطبق على طبقات التعديل", "Le mode de fusion ne s'applique pas aux calques de réglage", "El modo de fusión no se aplica a capas de ajuste", "Mischmodus gilt nicht für Anpassungsebenen", "Karışım modu ayar katmanlarına uygulanmaz",
            "Режим наложения не применяется к корректирующим слоям", "O modo de mesclagem não se aplica a camadas de ajuste", "Il metodo di fusione non si applica ai livelli di regolazione", "混合模式不适用于调整图层", "ब्लेंड मोड समायोजन परतों पर लागू नहीं होता", "بلینڈ موڈ ایڈجسٹمنٹ پرتوں پر لاگو نہیں ہوتا",
            "Mod adunan tidak terpakai pada lapisan pelarasan", "Mode campuran tidak berlaku untuk lapisan penyesuaian", "حالت ترکیب روی لایه تنظیم اعمال نمی‌شود", "د ګډولو حالت د سمون طبقو ته نه پلي کېږي", "Aralashtirish rejimi sozlash qatlamlariga taʼsir qilmaydi", "Gatyşdyrmak tertibi sazlama gatlaklaryna degişli däl",
        ],
        StrKey::FxDisabledAdjHint => [
            "Layer effects do not apply to adjustment layers", "المؤثرات لا تنطبق على طبقات التعديل", "Les effets ne s'appliquent pas aux calques de réglage", "Los efectos no se aplican a capas de ajuste", "Ebeneneffekte gelten nicht für Anpassungsebenen", "Katman efektleri ayar katmanlarına uygulanmaz",
            "Эффекты слоя не применяются к корректирующим слоям", "Os efeitos não se aplicam a camadas de ajuste", "Gli effetti non si applicano ai livelli di regolazione", "图层效果不适用于调整图层", "परत प्रभाव समायोजन परतों पर लागू नहीं होते", "پرت کے اثرات ایڈجسٹمنٹ پرتوں پر لاگو نہیں ہوتے",
            "Kesan lapisan tidak terpakai pada lapisan pelarasan", "Efek lapisan tidak berlaku untuk lapisan penyesuaian", "افکت‌ها روی لایه تنظیم اعمال نمی‌شوند", "د طبقې اغېزې د سمون طبقو ته نه پلي کېږي", "Qatlam effektlari sozlash qatlamlariga taʼsir qilmaydi", "Gatlak effektleri sazlama gatlaklaryna degişli däl",
        ],
        StrKey::FormatNotePng => [
            "Lossless, preserves transparency", "بلا فقدان، ويحفظ الشفافية", "Sans perte, conserve la transparence", "Sin pérdida, conserva la transparencia", "Verlustfrei, erhält Transparenz", "Kayıpsız, şeffaflığı korur",
            "Без потерь, сохраняет прозрачность", "Sem perdas, preserva transparência", "Senza perdite, preserva la trasparenza", "无损压缩，保留透明度", "बिना गुणवत्ता हानि, पारदर्शिता सुरक्षित", "بغیر نقصان، شفافیت محفوظ رکھتا ہے",
            "Tanpa kehilangan, kekalkan ketelusan", "Tanpa kompresi rugi, menjaga transparansi", "بدون افت کیفیت، با حفظ شفافیت", "بې له ضایع کېدو، روڼتیا ساتي", "Yoʻqotishsiz, shaffoflikni saqlaydi", "Ýitgisiz, durylygy saklaýar",
        ],
        StrKey::FormatNoteJpg => [
            "Smaller file size, no transparency", "حجم أصغر، دون شفافية", "Fichier plus léger, sans transparence", "Tamaño menor, sin transparencia", "Kleinere Datei, ohne Transparenz", "Daha küçük boyut, şeffaflık yok",
            "Меньший размер файла, без прозрачности", "Ficheiro menor, sem transparência", "File più leggero, senza trasparenza", "文件更小，不支持透明度", "छोटा फ़ाइल आकार, पारदर्शिता नहीं", "چھوٹا سائز، شفافیت کے بغیر",
            "Saiz fail lebih kecil, tiada ketelusan", "Ukuran lebih kecil, tanpa transparansi", "حجم کمتر، بدون شفافیت", "کوچنی اندازه، بې روڼتیا", "Kichik hajm, shaffofliksiz", "Kiçi ölçeg, durylyksyz",
        ],
        StrKey::FormatNoteWebp => [
            "Modern web format, smaller size", "صيغة ويب حديثة بحجم أصغر", "Format web moderne, plus léger", "Formato web moderno y ligero", "Modernes Webformat, kleine Datei", "Modern web biçimi, daha küçük boyut",
            "Современный веб-формат, малый размер", "Formato web moderno e compacto", "Formato web moderno, dimensioni ridotte", "现代网页格式，体积更小", "आधुनिक वेब प्रारूप, छोटा आकार", "جدید ویب فارمیٹ، کم حجم",
            "Format web moden, saiz lebih kecil", "Format web modern, ukuran kecil", "فرمت وب مدرن با حجم کمتر", "نوې وېب بڼه، کوچنی حجم", "Zamonaviy veb formati, kichik hajm", "Häzirki zaman web formaty, kiçi ölçeg",
        ],
        StrKey::FormatNoteOra => [
            "Editable project with all layers & masks", "مشروع قابل للتعديل بكامل الطبقات والأقنعة", "Projet modifiable avec calques et masques", "Proyecto editable con capas y máscaras", "Bearbeitbares Projekt mit Ebenen & Masken", "Tüm katman ve maskelerle düzenlenebilir proje",
            "Редактируемый проект со слоями и масками", "Projeto editável com camadas e máscaras", "Progetto modificabile con livelli e maschere", "保留全部图层和蒙版的可编辑项目", "सभी परतों और मास्क के साथ संपादन योग्य प्रोजेक्ट", "تمام پرتوں اور ماسک کے ساتھ قابل ترمیم پروجیکٹ",
            "Projek boleh sunting dengan lapisan & topeng", "Proyek dapat diedit dengan lapisan & masker", "پروژه قابل ویرایش با همه لایه‌ها و ماسک‌ها", "د ټولو طبقو او ماسکونو سره د سمون وړ پروژه", "Barcha qatlam va niqoblar bilan tahrirlanuvchi loyiha", "Ähli gatlaklar we maskalar bilen üýtgedilýän taslama",
        ],
        StrKey::FormatNoteSvg => [
            "Vector wrapper for web & print", "غلاف متجهي للويب والطباعة", "Conteneur vectoriel pour web et impression", "Contenedor vectorial para web e impresión", "Vektor-Container für Web & Druck", "Web ve baskı için vektör sarmalayıcı",
            "Векторная обёртка для веба и печати", "Contentor vetorial para web e impressão", "Contenitore vettoriale per web e stampa", "适用于网页和印刷的矢量封装", "वेब और प्रिंट के लिए वेक्टर रैपर", "ویب اور پرنٹ کے لیے ویکٹر فارمیٹ",
            "Pembungkus vektor untuk web & cetak", "Pembungkus vektor untuk web & cetak", "قالب برداری برای وب و چاپ", "د وېب او چاپ لپاره ویکتوري بڼه", "Veb va chop etish uchun vektor qobiq", "Web we çap üçin wektor gaby",
        ],
        StrKey::FormatNotePdf => [
            "Document ready for sharing & printing", "مستند جاهز للمشاركة والطباعة", "Document prêt pour le partage et l'impression", "Documento listo para compartir e imprimir", "Dokument bereit zum Teilen & Drucken", "Paylaşım ve baskıya hazır belge",
            "Документ готов к отправке и печати", "Documento pronto para partilha e impressão", "Documento pronto per condivisione e stampa", "适合分享和打印的文档格式", "साझा करने और प्रिंट के लिए तैयार दस्तावेज़", "شیئرنگ اور پرنٹ کے لیے تیار دستاویز",
            "Dokumen sedia untuk dikongsi & dicetak", "Dokumen siap dibagikan & dicetak", "سند آماده اشتراک‌گذاری و چاپ", "د شریکولو او چاپ لپاره چمتو سند", "Ulashish va chop etishga tayyor hujjat", "Paýlaşmaga we çapa taýýar resminama",
        ],
        StrKey::ZoomHint => [
            "Click to zoom in, right-click to zoom out", "انقر للتكبير، والنقر الأيمن للتصغير", "Cliquez pour zoomer, clic droit pour dézoomer", "Clic para acercar, clic derecho para alejar", "Klick zum Vergrößern, Rechtsklick zum Verkleinern", "Yakınlaştırmak için tıkla, uzaklaştırmak için sağ tıkla",
            "Щелчок — приблизить, правый щелчок — отдалить", "Clique para ampliar, clique direito para reduzir", "Fai clic per ingrandire, clic destro per ridurre", "左键放大，右键缩小", "ज़ूम इन के लिए क्लिक, ज़ूम आउट के लिए राइट-क्लिक", "زوم ان کے لیے کلک، زوم آؤٹ کے لیے رائٹ کلک",
            "Klik untuk zum masuk, klik kanan untuk zum keluar", "Klik untuk perbesar, klik kanan untuk perkecil", "کلیک برای بزرگ‌نمایی، راست‌کلیک برای کوچک‌نمایی", "د لویولو لپاره کلیک، د کوچني کولو لپاره ښی کلیک", "Kattalashtirish uchun bosing, kichiklashtirish uchun oʻng tugma", "Ulaltmak üçin basyň, kiçeltmek üçin sag basyň",
        ],
        StrKey::EyedropperHint => [
            "Click canvas to pick color", "انقر على اللوحة لالتقاط اللون", "Cliquez sur le canevas pour prélever la couleur", "Haz clic en el lienzo para tomar un color", "Auf die Leinwand klicken, um Farbe aufzunehmen", "Renk seçmek için tuvale tıklayın",
            "Нажмите на холст, чтобы выбрать цвет", "Clique na tela para escolher a cor", "Fai clic sulla tela per prelevare il colore", "点击画布吸取颜色", "रंग चुनने के लिए कैनवास पर क्लिक करें", "رنگ چننے کے لیے کینوس پر کلک کریں",
            "Klik kanvas untuk pilih warna", "Klik kanvas untuk memilih warna", "برای انتخاب رنگ روی بوم کلیک کنید", "د رنګ اخیستلو لپاره پر کینوس کلیک وکړئ", "Rang tanlash uchun tuvalga bosing", "Reňk saýlamak üçin kenwasa basyň",
        ],
    };
    table[idx]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_18_languages_non_empty_and_rtl() {
        assert_eq!(Lang::ALL.len(), 18);
        let codes: Vec<&str> = Lang::ALL.iter().map(|l| l.code()).collect();
        assert_eq!(
            codes,
            vec![
                "en", "ar", "fr", "es", "de", "tr", "ru", "pt", "it",
                "zh", "hi", "ur", "ms", "id", "fa", "ps", "uz", "tk"
            ]
        );
        for &lang in Lang::ALL {
            for &key in StrKey::ALL {
                let s = tr_lang(lang, key);
                assert!(!s.trim().is_empty(), "Empty string for {:?}.{:?}", lang, key);
            }
        }
        for &rtl in &[Lang::Ar, Lang::Ur, Lang::Fa, Lang::Ps] {
            assert!(rtl.is_rtl());
        }
        for &ltr in &[
            Lang::En, Lang::Fr, Lang::Es, Lang::De, Lang::Tr, Lang::Ru,
            Lang::Pt, Lang::It, Lang::Zh, Lang::Hi, Lang::Ms, Lang::Id,
            Lang::Uz, Lang::Tk,
        ] {
            assert!(!ltr.is_rtl());
        }
        assert_eq!(Lang::from_locale("prs_AF.UTF-8"), Lang::Fa);
        assert_eq!(Lang::from_locale("fa_AF.UTF-8"), Lang::Fa);
        assert_eq!(Lang::from_locale("fa-AF"), Lang::Fa);
        assert_eq!(Lang::from_locale("ar_EG.UTF-8"), Lang::Ar);
        assert_eq!(Lang::from_locale("unknown_XX"), Lang::En);
    }
}
