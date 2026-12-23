use crate::studio::{Studio, ACCENTS};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
pub const NAMES: [&str; 8] = [
    "English",
    "മലയാളം",
    "हिन्दी",
    "தமிழ்",
    "Español",
    "Français",
    "العربية",
    "Deutsch",
];
static LANGUAGE: AtomicUsize = AtomicUsize::new(0);
static FONT: AtomicUsize = AtomicUsize::new(0);
pub fn font() -> &'static str {
    crate::studio::FONTS[FONT.load(Relaxed)]
}
static STYLE: AtomicUsize = AtomicUsize::new(0);
#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        h: isize,
        path: *const u16,
        name: *const u16,
        flags: u32,
        typ: usize,
        data: *mut u32,
        size: *mut u32,
    ) -> i32;
}
pub fn apply(s: &Studio) {
    LANGUAGE.store(s.language, Relaxed);
    FONT.store(s.ui_font, Relaxed);
    let mut t = s.theme;
    if t == 2 {
        let mut light = 0u32;
        let mut n = 4;
        unsafe {
            RegGetValueW(
                -2147483647,
                crate::wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
                    .as_ptr(),
                crate::wide("AppsUseLightTheme").as_ptr(),
                16,
                0,
                &mut light,
                &mut n,
            );
        }
        t = usize::from(light != 0);
    }
    STYLE.store(t * 10 + s.accent, Relaxed);
}
pub fn palette(theme: usize, accent: usize) -> [u32; 8] {
    match theme {
        1 => [
            0xeff1f5, 0xffffff, 0xdfe5ed, 0xcde1ff, 0x8ac3ff, 0x074c97, 0x131b29, 0x445166,
        ],
        3 => [
            0x071915, 0x102b25, 0x214139, 0x55302f, 0xaf2943, 0xffd28c, 0xfffaf0, 0xb5cebe,
        ],
        4 => [
            0x0b0b1b, 0x17182f, 0x2c2d49, 0x3c3465, 0x7053cc, 0xc9baff, 0xf8f7ff, 0xb3b3cd,
        ],
        5 => [
            0x0b1516, 0x152525, 0x253b39, 0x193f39, 0x007861, 0x65e8bb, 0xf5fff6, 0xb8cec2,
        ],
        6 => [
            0x0e1015,
            0x181c24,
            0x282f3c,
            crate::scene::mix(0x111620, ACCENTS[accent], 0.34),
            ACCENTS[accent],
            crate::scene::mix(ACCENTS[accent], 0xffffff, 0.63),
            0xf7f8ff,
            0xb8bed0,
        ],
        7 => [
            0x1e1420, 0x302033, 0x472f43, 0x62364d, 0xa62d5e, 0xffaccb, 0xfff6fa, 0xe2c4d3,
        ],
        8 => [
            0x1a162b, 0x28223f, 0x393351, 0x4c3e69, 0x7144b0, 0xd8baff, 0xfaf6ff, 0xccc4e2,
        ],
        9 => [
            0x142019, 0x213228, 0x334637, 0x415737, 0x3d6e34, 0xc0ec92, 0xf6ffef, 0xc6d7bc,
        ],
        10 => [
            0x231819, 0x362526, 0x4a3433, 0x613d32, 0x9d4226, 0xffbf93, 0xfff7ec, 0xe4cabc,
        ],
        11 => [
            0x101c2c, 0x1b2d42, 0x2b4058, 0x304e68, 0x236291, 0x96e6ff, 0xf4fbff, 0xc2d5e8,
        ],
        2 => [
            0x394052, 0xbecada, 0x889bb2, 0x54759e, 0x80b2ea, 0xa2ceff, 0xffffff, 0xeff1f5,
        ],
        _ => [
            0x080809, 0x19191d, 0x27272a, 0x13283d, 0x0968c7, 0x61b3ff, 0xf5f5f7, 0xa1a4af,
        ],
    }
}
const RAW: u32 = 0x01000000;
pub const DANGER: u32 = 0xb52646;
pub const ON_DANGER: u32 = 0xffffff;
fn playback_pair([bg, _, _, _, _, sky, text, _]: [u32; 8], hover: f32) -> (u32, u32) {
    (crate::scene::mix(text, sky, hover * 0.35), bg)
}
pub fn playback(hover: f32) -> (u32, u32) {
    let cfg = STYLE.load(Relaxed);
    let (face, symbol) = playback_pair(palette(cfg / 10, cfg % 10), hover);
    (face | RAW, symbol | RAW)
}
fn hover_fill(fill: u32, target: u32, hover: f32) -> u32 {
    crate::scene::mix(fill, target, hover * 0.055)
}
pub fn button_fill(token: u32, hover: f32) -> u32 {
    let target = match token {
        0x0784f5 => color(0x080809),
        DANGER => 0x000000,
        _ => color(0xf5f5f7),
    };
    RAW | hover_fill(color(token), target, hover)
}
pub fn color(c: u32) -> u32 {
    let cfg = STYLE.load(Relaxed);
    if c & RAW != 0 {
        return c & 0xffffff;
    }
    if cfg / 10 == 0 && c != 0x0784f5 {
        return c;
    }
    let [bg, panel, button, active, accent, sky, text, dim] = palette(cfg / 10, cfg % 10);
    match c {
        0x080809 => bg,
        0x19191d => panel,
        0x27272a | 0x36363e | 0x404046 | 0x252529 | 0x30242b => button,
        0x13283d | 0x091e32 | 0x1a3a59 | 0x142d46 | 0x202e40 | 0x42303a => active,
        0x0784f5 => accent,
        0x61b3ff | 0x69baff => sky,
        0xf5f5f7 | 0xececf2 | 0xe1e6ef => text,
        0xa1a4af | 0x93939f | 0xb4b9c6 | 0xb3b7c4 | 0xa5a9b7 => dim,
        0x101115 if cfg / 10 == 1 => panel,
        0x501827 if cfg / 10 == 1 => 0xffdce2,
        0xff9099 | 0xff394a | 0xff485e | 0xff4357 if cfg / 10 == 1 => 0xa7193d,
        0x31bcaa | 0x39aa99 | 0x42e8be if cfg / 10 == 1 => 0x005c51,
        0xffb846 if cfg / 10 == 1 => 0x814100,
        0x14223a | 0x493765 | 0x184d88 | 0x102627 | 0x103936 | 0x37373c | 0x405575
            if cfg / 10 == 1 =>
        {
            0xbdd5ed
        }
        0x69dfb3 | 0xffbe77 if cfg / 10 == 1 => 0x005839,
        _ => c,
    }
}
pub fn rtl(t: &str) -> bool {
    t.chars()
        .find(|c| c.is_alphabetic())
        .is_some_and(|c| matches!(c as u32, 0x590..=0x8ff))
}
pub fn tr(t: &str) -> &str {
    let lang = LANGUAGE.load(Relaxed);
    if lang == 0 {
        return t;
    }
    let fields=match t.trim(){
"Settings"=>["ക്രമീകരണങ്ങൾ","सेटिंग्स","அமைப்புகள்","Ajustes","Paramètres","الإعدادات","Einstellungen"],
"General"=>["പൊതുവായത്","सामान्य","பொது","General","Général","عام","Allgemein"],
"Recording"=>["റെക്കോർഡിങ്","रिकॉर्डिंग","பதிவு","Grabación","Enregistrement","التسجيل","Aufnahme"],
"Motion"=>["ചലനം","गति","இயக்கம்","Movimiento","Mouvement","الحركة","Bewegung"],
"Shortcuts"=>["കുറുക്കുവഴികൾ","शॉर्टकट","குறுக்குவழிகள்","Atajos","Raccourcis","الاختصارات","Tastenkürzel"],
"Workspace"=>["പ്രവർത്തനസ്ഥലം","कार्यस्थान","பணியிடம்","Espacio de trabajo","Espace de travail","مساحة العمل","Arbeitsbereich"],
"Appearance"=>["രൂപം","दिखावट","தோற்றம்","Apariencia","Apparence","المظهر","Darstellung"],
"Language"=>["ഭാഷ","भाषा","மொழி","Idioma","Langue","اللغة","Sprache"],
"Interface language"=>["ഇന്റർഫേസ് ഭാഷ","इंटरफ़ेस भाषा","இடைமுக மொழி","Idioma de interfaz","Langue de l’interface","لغة الواجهة","Sprache der Oberfläche"],
"About and updates"=>["വിവരവും പുതുക്കലുകളും","जानकारी और अपडेट","விவரமும் புதுப்பிப்புகளும்","Información y novedades","À propos et mises à jour","حول التطبيق والتحديثات","Info und Updates"],
"Original recordings folder"=>["റെക്കോർഡിങ് ഫോൾഡർ","मूल रिकॉर्डिंग फ़ोल्डर","பதிவுகள் கோப்புறை","Carpeta de grabaciones","Dossier des enregistrements","مجلد التسجيلات الأصلية","Aufnahmeordner"],
"Open folder"=>["ഫോൾഡർ തുറക്കുക","फ़ोल्डर खोलें","திறக்கவும்","Abrir carpeta","Ouvrir le dossier","فتح المجلد","Ordner öffnen"],
"Change folder"=>["മാറ്റുക","फ़ोल्डर बदलें","மாற்றவும்","Cambiar carpeta","Changer","تغيير المجلد","Ordner ändern"],
"Use recordings"=>["റെക്കോർഡിങ് പാത","रिकॉर्डिंग फ़ोल्डर","பதிவு கோப்புறை","Usar grabaciones","Même dossier","مجلد التسجيلات","Wie Aufnahme"],
"Export folder"=>["എക്സ്പോർട്ട് ഫോൾഡർ","निर्यात फ़ोल्डर","ஏற்றுமதி கோப்புறை","Carpeta de salida","Dossier d’export","مجلد التصدير","Exportordner"],
"Same as recordings"=>["റെക്കോർഡിങ് ഫോൾഡർ തന്നെ","रिकॉर्डिंग के समान","பதிவுகள் போல","Como grabaciones","Comme les captures","مثل التسجيلات","Wie Aufnahmen"],
"Show full path"=>["മുഴുവൻ പാത കാണുക","पूरा पथ देखें","முழுப் பாதை","Ver ruta completa","Voir le chemin","عرض المسار الكامل","Pfad anzeigen"],
"Recording quality"=>["റെക്കോർഡിങ് നിലവാരം","रिकॉर्डिंग गुणवत्ता","பதிவுத் தரம்","Calidad de grabación","Qualité d’enregistrement","جودة التسجيل","Aufnahmequalität"],
"Zoom on click"=>["ക്ലിക്കിൽ സൂം","क्लिक पर ज़ूम","கிளிக்கில் பெரிதாக்கு","Zoom al pulsar","Zoom au clic","تكبير عند النقر","Zoom bei Klick"],
"Cinematic by default"=>["സിനിമാറ്റിക് രീതി","सिनेमाई मोड","திரைப்பட முறை","Modo cine por defecto","Mode cinéma par défaut","الوضع السينمائي الافتراضي","Kinomodus als Standard"],
"Smooth cursor"=>["മൃദുവായ ചലനം","सुचारु कर्सर","சீரான சுட்டி","Suavizar cursor","Lisser le curseur","تنعيم المؤشر","Zeiger glätten"],
"On"=>["ഓൺ","चालू","இயக்கு","Sí","Oui","تشغيل","An"],
"Off"=>["ഓഫ്","बंद","நிறுத்து","No","Non","إيقاف","Aus"],
"Fixed shortcuts"=>["സ്ഥിരം കുറുക്കുവഴികൾ","स्थायी शॉर्टकट","நிலையான விசைகள்","Atajos fijos","Raccourcis fixes","اختصارات ثابتة","Feste Kürzel"],
"Editor shortcuts"=>["എഡിറ്റർ കുറുക്കുവഴികൾ","संपादक शॉर्टकट","தொகுப்பு விசைகள்","Atajos del editor","Raccourcis de l’éditeur","اختصارات المحرر","Editor-Tasten"],
"Reset shortcuts"=>["പുനഃക്രമീകരിക്കുക","रीसेट करें","மீட்டமை","Restablecer","Réinitialiser","إعادة الضبط","Zurücksetzen"],
"Play / pause"=>["പ്ലേ / താൽക്കാലിക വിരാമം","चलाएँ / रोकें","இயக்கு / நிறுத்து","Reproducir / pausa","Lecture / pause","تشغيل / إيقاف مؤقت","Start / Pause"],
"Previous frame"=>["മുൻ ഫ്രെയിം","पिछला फ्रेम","முந்தைய சட்டம்","Fotograma anterior","Image précédente","الإطار السابق","Vorheriges Bild"],
"Next frame"=>["അടുത്ത ഫ്രെയിം","अगला फ्रेम","அடுத்த சட்டம்","Fotograma siguiente","Image suivante","الإطار التالي","Nächstes Bild"],
"Rewind"=>["തുടക്കത്തിലേക്ക്","शुरुआत पर","தொடக்கத்திற்கு","Rebobinar","Retour au début","رجوع للبداية","Zurückspulen"],
"Delete selected"=>["തിരഞ്ഞെടുത്തത് നീക്കുക","चयन हटाएँ","தேர்வை நீக்கு","Eliminar selección","Supprimer la sélection","حذف المحدد","Auswahl löschen"],
"Split"=>["വിഭജിക്കുക","विभाजित करें","பிரி","Dividir","Scinder","تقسيم","Teilen"],
"Import audio"=>["ശബ്ദം ചേർക്കുക","ऑडियो जोड़ें","ஒலி சேர்","Importar audio","Importer le son","استيراد صوت","Audio importieren"],
"Active workspace"=>["നിലവിലെ പ്രവർത്തനസ്ഥലം","सक्रिय कार्यस्थान","தற்போதைய பணியிடம்","Espacio activo","Espace actif","مساحة العمل الحالية","Aktiver Bereich"],
"Save"=>["സൂക്ഷിക്കുക","सहेजें","சேமி","Guardar","Enregistrer","حفظ","Speichern"],
"Save as"=>["പേരിട്ട് സൂക്ഷിക്കുക","नए नाम से सहेजें","பெயரிட்டு சேமி","Guardar como","Enregistrer sous","حفظ باسم","Speichern unter"],
"Reset to saved"=>["മുൻപത്തെ രൂപം","सहेजा रूप लाएँ","சேமித்ததை மீட்டு","Restaurar guardado","Version enregistrée","استعادة المحفوظ","Gespeichertes laden"],
"Restore default"=>["ആദ്യ രൂപം","मूल रूप लाएँ","இயல்புநிலை","Predeterminado","Par défaut","استعادة الافتراضي","Standardlayout"],
"Workspace name"=>["പ്രവർത്തനസ്ഥലത്തിന്റെ പേര്","कार्यस्थान का नाम","பணியிடப் பெயர்","Nombre del espacio","Nom de l’espace","اسم مساحة العمل","Name des Arbeitsbereichs"],
"Default"=>["സ്ഥിരം","डिफ़ॉल्ट","இயல்பு","Por defecto","Par défaut","افتراضي","Standard"],
"Theme"=>["തീം","थीम","கருப்பொருள்","Tema","Thème","السمة","Design"],
"Dark"=>["ഇരുണ്ടത്","गहरा","இருண்ட","Oscuro","Sombre","داكن","Dunkel"],
"Light"=>["വെളുത്തത്","हल्का","வெளிர்","Claro","Clair","فاتح","Hell"],
"System default"=>["സിസ്റ്റം അനുസരിച്ച്","सिस्टम डिफ़ॉल्ट","கணினி அமைப்பு","Sistema","Système","حسب النظام","Systemstandard"],
"Christmas"=>["ക്രിസ്മസ്","क्रिसमस","கிறிஸ்துமஸ்","Navidad","Noël","عيد الميلاد","Weihnachten"],
"Midnight"=>["അർധരാത്രി","मध्यरात्रि","நள்ளிரவு","Medianoche","Minuit","منتصف الليل","Mitternacht"],
"Forest"=>["കാട്","वन","காடு","Bosque","Forêt","الغابة","Wald"],
"Custom"=>["ഇഷ്ടാനുസൃതം","कस्टम","தனிப்பயன்","Personalizado","Personnalisé","مخصص","Benutzerdefiniert"],
"Custom accent"=>["ഇഷ്ടനിറം","पसंदीदा रंग","விருப்ப நிறம்","Color de énfasis","Couleur d’accent","لون التمييز","Akzentfarbe"],
"Check for updates"=>["പുതുക്കൽ പരിശോധിക്കുക","अपडेट जाँचें","புதுப்பிப்புகளைச் சரிபார்","Buscar actualizaciones","Vérifier les mises à jour","البحث عن تحديثات","Updates suchen"],
"Release notes"=>["പതിപ്പ് വിവരങ്ങൾ","रिलीज़ नोट्स","பதிப்பு விவரங்கள்","Notas de versión","Notes de version","ملاحظات الإصدار","Versionshinweise"],
"View source on GitHub"=>["GitHub-ൽ കോഡ് കാണുക","GitHub पर कोड देखें","GitHub இல் குறியீடு","Ver código en GitHub","Voir le code sur GitHub","عرض المصدر على GitHub","Quellcode auf GitHub"],
"Scene"=>["ദൃശ്യം","दृश्य","காட்சி","Escena","Scène","المشهد","Szene"],
"Cursor"=>["കർസർ","कर्सर","சுட்டி","Cursor","Curseur","المؤشر","Zeiger"],
"Zoom"=>["സൂം","ज़ूम","பெரிதாக்கு","Zoom","Zoom","تكبير","Zoom"],
"Ratio"=>["അനുപാതം","अनुपात","விகிதம்","Relación","Ratio","النسبة","Format"],
"Crop"=>["മുറിക്കുക","क्रॉप","செதுக்கு","Recortar","Recadrer","اقتصاص","Zuschneiden"],
"Export"=>["കയറ്റുമതി","निर्यात","ஏற்றுமதி","Exportar","Exporter","تصدير","Export"],
"Reset"=>["റീസെറ്റ്","रीसेट","மீட்டு","Reiniciar","Rétablir","ضبط","Reset"],
"Wallpapers"=>["പശ്ചാത്തലം","वॉलपेपर","பின்னணி","Fondos","Fonds","الخلفيات","Hintergründe"],
"Colors"=>["നിറങ്ങൾ","रंग","நிறங்கள்","Colores","Couleurs","الألوان","Farben"],
"Padding"=>["അകലം","अंतर","இடைவெளி","Margen","Marge","الهامش","Abstand"],
"Blur"=>["മങ്ങൽ","धुंधलापन","மங்கல்","Desenfoque","Flou","تمويه","Unschärfe"],
"Shadow"=>["നിഴൽ","छाया","நிழல்","Sombra","Ombre","الظل","Schatten"],
"Show cursor"=>["കർസർ കാണിക്കുക","कर्सर दिखाएँ","சுட்டியைக் காட்டு","Mostrar cursor","Afficher le curseur","عرض المؤشر","Zeiger anzeigen"],
"Click effects"=>["ക്ലിക്ക് ഇഫക്റ്റുകൾ","क्लिक प्रभाव","கிளிக் விளைவுகள்","Efectos de clic","Effets de clic","تأثيرات النقر","Klickeffekte"],
"Apply"=>["നടപ്പാക്കുക","लागू करें","பயன்படுத்து","Aplicar","Appliquer","تطبيق","Anwenden"],
"Cancel"=>["റദ്ദാക്കുക","रद्द करें","ரத்து","Cancelar","Annuler","إلغاء","Abbrechen"],
"Record"=>["റെക്കോർഡ്","रिकॉर्ड","பதிவு","Grabar","Enregistrer","تسجيل","Aufnahme"],
"Stop"=>["നിർത്തുക","रोकें","நிறுத்து","Parar","Arrêter","إيقاف","Stopp"],
"Stop • REC"=>["നിർത്തുക","रोकें","நிறுத்து","Parar","Arrêter","إيقاف","Stopp"],
"Mini bar"=>["മിനി ബാർ","मिनी बार","சிறு பட்டி","Minibarra","Mini barre","شريط مصغر","Minileiste"],
"Play"=>["പ്ലേ","चलाएँ","இயக்கு","Reproducir","Lire","تشغيل","Abspielen"],
"Pause"=>["വിരാമം","विराम","இடைநிறுத்து","Pausa","Pause","إيقاف مؤقت","Pause"],
"+ Add"=>["+ ചേർക്ക്","+ जोड़ें","+ சேர்","+ Añadir","+ Ajout","+ أضف","+ Neu"],
"+ Zoom"=>["+ സൂം","+ ज़ूम","+ அளவு","+ Zoom","+ Zoom","+ تكبير","+ Zoom"],
"Import audio from device…"=>["ഓഡിയോ ചേർക്കുക…","ऑडियो चुनें…","ஒலி சேர்க்க…","Importar audio…","Importer le son…","استيراد صوت…","Audio laden…"],
"Mute"=>["മ്യൂട്ട്","मौन","முடக்கு","Silenciar","Couper","كتم","Stumm"],
"Unmute"=>["ശബ്ദം","सुनें","இயக்கு","Activar","Activer","إلغاء الكتم","Ton an"],
"Save to device"=>["ഉപകരണത്തിൽ സൂക്ഷിക്കുക","डिवाइस पर सहेजें","சாதனத்தில் சேமி","Guardar en dispositivo","Enregistrer en local","حفظ على الجهاز","Lokal speichern"],
"Frame rate"=>["ഫ്രെയിം നിരക്ക്","फ्रेम दर","சட்ட வீதம்","Fotogramas por segundo","Cadence","معدل الإطارات","Bildrate"],
"Resolution"=>["റെസലൂഷൻ","रिज़ॉल्यूशन","தெளிவுத்திறன்","Resolución","Résolution","الدقة","Auflösung"],
"COUNTDOWN DELAY"=>["കൗണ്ട്ഡൗൺ","उलटी गिनती","கவுண்டவுன்","CUENTA ATRÁS","COMPTE À REBOURS","العد التنازلي","COUNTDOWN"],
"RECORDING SOURCE"=>["റെക്കോർഡിങ് ഉറവിടം","रिकॉर्डिंग स्रोत","பதிவு மூலம்","FUENTE","SOURCE","مصدر التسجيل","AUFNAHMEQUELLE"],
"COMPUTER AUDIO"=>["കമ്പ്യൂട്ടർ ശബ്ദം","कंप्यूटर ऑडियो","கணினி ஒலி","AUDIO DEL EQUIPO","SON DE L’ORDINATEUR","صوت الكمبيوتر","COMPUTER-AUDIO"],
"MICROPHONE"=>["മൈക്രോഫോൺ","माइक्रोफ़ोन","ஒலிவாங்கி","MICRÓFONO","MICROPHONE","الميكروفون","MIKROFON"],
"No delay"=>["ഉടൻ","तुरंत","உடனே","Sin demora","Sans délai","بدون تأخير","Sofort"],
"Choose source"=>["ഉറവിടം","स्रोत चुनें","மூலம் தேர்","Elegir fuente","Choisir source","اختر المصدر","Quelle wählen"],
"Drag to move"=>["വലിച്ചു നീക്കുക","खींचकर ले जाएँ","இழுத்து நகர்த்து","Arrastrar para mover","Faire glisser","اسحب للتحريك","Ziehen zum Bewegen"],
"Home • Show editor"=>["ഹോം • എഡിറ്റർ","होम • संपादक","முகப்பு • தொகுப்பு","Inicio • Editor","Accueil • Éditeur","الرئيسية • المحرر","Start • Editor"],
"Settings saved on this PC."=>["ക്രമീകരണങ്ങൾ സൂക്ഷിച്ചു.","सेटिंग्स सहेजी गईं।","அமைப்புகள் சேமிக்கப்பட்டன.","Ajustes guardados.","Paramètres enregistrés.","تم حفظ الإعدادات.","Einstellungen gespeichert."],
"Choose a readable WAV or MP3 file."=>["WAV അല്ലെങ്കിൽ MP3 തിരഞ്ഞെടുക്കുക.","WAV या MP3 फ़ाइल चुनें।","WAV அல்லது MP3 ஐத் தேர்ந்தெடுக்கவும்.","Elige un WAV o MP3 válido.","Choisissez un WAV ou MP3 valide.","اختر ملف WAV أو MP3 صالحًا.","Gültige WAV- oder MP3-Datei wählen."],
"Choose recordings folder"=>["റെക്കോർഡിങ് ഫോൾഡർ തിരഞ്ഞെടുക്കുക","रिकॉर्डिंग फ़ोल्डर चुनें","பதிவு கோப்புறை தேர்வு","Elegir carpeta de grabación","Choisir le dossier de capture","اختر مجلد التسجيلات","Aufnahmeordner wählen"],
"Choose export folder"=>["എക്സ്പോർട്ട് ഫോൾഡർ തിരഞ്ഞെടുക്കുക","निर्यात फ़ोल्डर चुनें","ஏற்றுமதி கோப்புறையைத் தேர்","Elegir carpeta de salida","Choisir le dossier d’export","اختر مجلد التصدير","Exportordner wählen"],
"WINDOW"=>["വിൻഡോ","विंडो","சாளரம்","VENTANA","FENÊTRE","نافذة","FENSTER"],
"FULL SCREEN"=>["മുഴുവൻ സ്ക്രീൻ","पूरी स्क्रीन","முழுத் திரை","PANTALLA","PLEIN ÉCRAN","ملء الشاشة","VOLLBILD"],
"GET READY"=>["തയ്യാറാകുക","तैयार रहें","தயாராகவும்","PREPÁRATE","PRÊT","استعد","BEREIT"],
"Start recording"=>["റെക്കോർഡിങ് തുടങ്ങുക","रिकॉर्डिंग शुरू करें","பதிவைத் தொடங்கு","Iniciar grabación","Démarrer","بدء التسجيل","Aufnahme starten"],
"Stop and save"=>["നിർത്തി സൂക്ഷിക്കുക","रोकें और सहेजें","நிறுத்திச் சேமி","Parar y guardar","Arrêter et enregistrer","إيقاف وحفظ","Stoppen und speichern"],
"Close mini bar"=>["മിനി ബാർ അടയ്ക്കുക","मिनी बार बंद करें","பட்டியை மூடு","Cerrar minibarra","Fermer la barre","إغلاق الشريط","Minileiste schließen"],
"Cancel countdown"=>["കൗണ്ട്ഡൗൺ റദ്ദാക്കുക","गिनती रद्द करें","எண்ணிக்கையை ரத்துசெய்","Cancelar cuenta atrás","Annuler le décompte","إلغاء العد التنازلي","Countdown abbrechen"],
"Select a window or a full display"=>["വിൻഡോ അല്ലെങ്കിൽ സ്ക്രീൻ തിരഞ്ഞെടുക്കുക","विंडो या स्क्रीन चुनें","சாளரம் அல்லது திரையைத் தேர்","Elige una ventana o pantalla","Choisir une fenêtre ou un écran","اختر نافذة أو شاشة","Fenster oder Bildschirm wählen"],
"Includes all apps on this output"=>["എല്ലാ ആപ്പുകളുടെയും ശബ്ദം","सभी ऐप की आवाज़","அனைத்து செயலிகளின் ஒலி","Incluye todas las aplicaciones","Son de toutes les applications","يشمل كل التطبيقات","Ton aller Apps"],
"Select a microphone to record it"=>["മൈക്രോഫോൺ തിരഞ്ഞെടുക്കുക","माइक्रोफ़ोन चुनें","ஒலிவாங்கியைத் தேர்","Elige un micrófono","Choisir un microphone","اختر ميكروفونًا","Mikrofon wählen"],
"Choose source in Mini bar"=>["മിനി ബാറിൽ ഉറവിടം തിരഞ്ഞെടുക്കുക","मिनी बार में स्रोत चुनें","பட்டியில் மூலம் தேர்வு","Elige una fuente en la barra","Choisir la source dans la barre","اختر مصدرًا من الشريط","Quelle in Minileiste wählen"],
"Choose a source in the mini bar, then press Record."=>["വിൻഡോ തിരഞ്ഞെടുത്ത് റെക്കോർഡ് അമർത്തുക.","विंडो चुनें और रिकॉर्ड दबाएँ।","சாளரத்தைத் தேர்ந்து பதிவு அழுத்தவும்.","Elige una ventana y pulsa Grabar.","Choisissez une fenêtre puis lancez la capture.","اختر نافذة ثم اضغط تسجيل.","Fenster wählen und Aufnahme starten."],
"Your recording timeline will appear here"=>["റെക്കോർഡിങ് ഇവിടെ കാണാം","रिकॉर्डिंग यहाँ दिखेगी","பதிவு இங்கே தோன்றும்","Tu grabación aparecerá aquí","Votre enregistrement apparaîtra ici","سيظهر التسجيل هنا","Hier erscheint die Aufnahme"],
"Width"=>["വീതി","चौड़ाई","அகலம்","Ancho","Largeur","العرض","Breite"],
"Height"=>["ഉയരം","ऊँचाई","உயரம்","Alto","Hauteur","الارتفاع","Höhe"],
"Left"=>["ഇടത്","बायाँ","இடது","Izquierda","Gauche","يسار","Links"],
"Right"=>["വലത്","दायाँ","வலது","Derecha","Droite","يمين","Rechts"],
"Top"=>["മുകളിൽ","ऊपर","மேல்","Arriba","Haut","أعلى","Oben"],
"Bottom"=>["താഴെ","नीचे","கீழ்","Abajo","Bas","أسفل","Unten"],
"Edit crop"=>["മുറിക്കൽ മാറ്റുക","क्रॉप बदलें","செதுக்கலை மாற்று","Editar recorte","Modifier le cadre","تعديل الاقتصاص","Zuschnitt ändern"],
"Reposition"=>["സ്ഥാനം മാറ്റുക","स्थान बदलें","இடம் மாற்று","Reposicionar","Repositionner","تغيير الموضع","Verschieben"],
"Reset position"=>["സ്ഥാനം പുനഃക്രമീകരിക്കുക","स्थान रीसेट करें","இடத்தை மீட்டு","Restablecer posición","Réinitialiser la position","إعادة ضبط الموضع","Position zurücksetzen"],
"Drag edges or move the box"=>["അരികുകളോ ചതുരമോ നീക്കുക","किनारे या बॉक्स खींचें","விளிம்புகளை இழுக்கவும்","Arrastra bordes o marco","Glisser les bords ou le cadre","اسحب الحواف أو الإطار","Kanten oder Rahmen ziehen"],
"Cursor size"=>["കർസർ വലുപ്പം","कर्सर आकार","சுட்டி அளவு","Tamaño del cursor","Taille du curseur","حجم المؤشر","Zeigergröße"],
"Scale on click"=>["ക്ലിക്കിൽ വലുതാക്കുക","क्लिक पर बढ़ाएँ","கிளிக்கில் பெரிதாக்கு","Ampliar al pulsar","Agrandir au clic","تكبير بالنقر","Bei Klick vergrößern"],
"Hide when idle"=>["നിശ്ചലമായാൽ മറയ്ക്കുക","निष्क्रिय होने पर छिपाएँ","ஓய்வில் மறை","Ocultar en reposo","Masquer au repos","إخفاء عند السكون","Bei Ruhe ausblenden"],
"No zoom selected"=>["സൂം തിരഞ്ഞെടുത്തിട്ടില്ല","ज़ूम नहीं चुना","தேர்வு இல்லை","Sin zoom seleccionado","Aucun zoom sélectionné","لم يُحدّد تكبير","Kein Zoom gewählt"],
"Mode"=>["രീതി","मोड","முறை","Modo","Mode","الوضع","Modus"],
"Auto"=>["ഓട്ടോ","स्वतः","தானாக","Auto","Auto","تلقائي","Auto"],
"Manual"=>["മാനുവൽ","मैनुअल","கைமுறை","Manual","Manuel","يدوي","Manuell"],
"Delete Zoom"=>["സൂം നീക്കുക","ज़ूम हटाएँ","நீக்கு","Eliminar zoom","Supprimer le zoom","حذف التكبير","Zoom löschen"],
"Clear All Zooms"=>["എല്ലാ സൂമും നീക്കുക","सभी ज़ूम हटाएँ","அனைத்தையும் நீக்கு","Borrar todos los zooms","Tout effacer","حذف كل التكبيرات","Alle Zooms löschen"],
"Current"=>["നിലവിൽ","वर्तमान","நடப்பு","Actual","Actuel","الحالي","Aktuell"],
"Cancel export"=>["കയറ്റുമതി റദ്ദാക്കുക","निर्यात रद्द करें","ஏற்றுமதியை ரத்துசெய்","Cancelar exportación","Annuler l’export","إلغاء التصدير","Export abbrechen"],
"Exporting…"=>["കയറ്റുന്നു…","निर्यात…","ஏற்றுமதி…","Exportando…","Export…","تصدير…","Export…"],
"Export folder • Same as recordings"=>["റെക്കോർഡിങ് ഫോൾഡറിൽ","रिकॉर्डिंग फ़ोल्डर में","பதிவு கோப்புறையில்","Destino de grabaciones","Dossier des captures","نفس مجلد التسجيلات","Wie Aufnahmeordner"],
"Record a take first"=>["ആദ്യം റെക്കോർഡ് ചെയ്യുക","पहले रिकॉर्ड करें","முதலில் பதிவு செய்","Primero graba","Enregistrer d’abord","سجّل أولًا","Zuerst aufnehmen"],
"New recordings save here. Existing files stay where they are."=>["പുതിയ റെക്കോർഡിങ്ങുകൾ ഇവിടെ സൂക്ഷിക്കും. പഴയവ മാറ്റില്ല.","नई रिकॉर्डिंग यहाँ सहेजी जाएँगी। पुरानी फ़ाइलें नहीं हटेंगी।","புதிய பதிவுகள் இங்கே சேமிக்கப்படும். பழைய கோப்புகள் நகராது.","Aquí se guardan las nuevas grabaciones. Las anteriores no se mueven.","Les nouvelles captures sont enregistrées ici. Les fichiers existants restent en place.","تُحفظ التسجيلات الجديدة هنا دون نقل الملفات الحالية.","Nur neue Aufnahmen werden hier gespeichert. Bestehende Dateien bleiben erhalten."],
"Untranslated text appears in English."=>["പരിഭാഷ ഇല്ലാത്ത ഭാഗങ്ങൾ ഇംഗ്ലീഷിൽ കാണിക്കും.","बिना अनुवाद का पाठ अंग्रेज़ी में दिखेगा।","மொழிபெயர்க்காத உரை ஆங்கிலத்தில் தோன்றும்.","El texto sin traducir se muestra en inglés.","Le texte non traduit reste en anglais.","تظهر النصوص غير المترجمة بالإنجليزية.","Nicht übersetzte Texte erscheinen auf Englisch."],
"Select a video or audio clip first."=>["ആദ്യം വീഡിയോയോ ശബ്ദമോ തിരഞ്ഞെടുക്കുക.","पहले वीडियो या ऑडियो क्लिप चुनें।","முதலில் ஒலி அல்லது காணொளியைத் தேர்ந்தெடுக்கவும்.","Selecciona un clip primero.","Sélectionnez un clip d’abord.","اختر مقطعًا أولًا.","Zuerst einen Clip auswählen."],
"Enter a unique workspace name."=>["പുതിയ പേര് നൽകുക.","नया नाम दर्ज करें।","புதிய பெயரை உள்ளிடவும்.","Escribe un nombre único.","Choisissez un nom unique.","أدخل اسمًا فريدًا.","Eindeutigen Namen eingeben."],
"Import wallpaper"=>["ചിത്രം ചേർക്കുക","चित्र जोड़ें","படம் சேர்","Importar fondo","Importer un fond","استيراد خلفية","Hintergrund laden"],
"Choose a local wallpaper file."=>["ലോക്കൽ ചിത്രം തിരഞ്ഞെടുക്കുക.","स्थानीय चित्र चुनें।","உள்ளூர் படத்தைத் தேர்ந்தெடுக்கவும்.","Elige una imagen local.","Choisissez une image locale.","اختر صورة محلية.","Lokales Bild auswählen."],
"Close settings"=>["ക്രമീകരണങ്ങൾ അടയ്ക്കുക","सेटिंग्स बंद करें","அமைப்புகளை மூடு","Cerrar ajustes","Fermer les paramètres","إغلاق الإعدادات","Einstellungen schließen"],
"Wallpaper applied."=>["ചിത്രം ചേർത്തു.","चित्र लगाया गया।","படம் அமைக்கப்பட்டது.","Fondo aplicado.","Fond appliqué.","تم تطبيق الخلفية.","Hintergrund übernommen."],
_=>return t};
    fields[lang - 1]
}

pub fn christmas() -> bool {
    STYLE.load(Relaxed) / 10 == 3
}

#[cfg(test)]
#[test]
fn preset_text_contrast() {
    let light = |rgb: u32| {
        let channel = |shift: u32| {
            let v = ((rgb >> shift) & 255) as f64 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    };
    let contrast = |a, b| {
        let (x, y) = (light(a) + 0.05, light(b) + 0.05);
        x.max(y) / x.min(y)
    };
    for theme in 0..crate::studio::THEMES.len() {
        if theme == 2 {
            continue;
        }
        for custom in 0..ACCENTS.len() {
            let colors = palette(theme, custom);
            let [bg, panel, button, active, accent, sky, text, dim] = colors;
            for step in 0..=32 {
                let hover = step as f32 / 32.;
                let (face, symbol) = playback_pair(colors, hover);
                assert!(contrast(face, symbol) >= 4.5 && contrast(face, panel) >= 3.);
                for fill in [bg, panel, button, active] {
                    let surface = hover_fill(fill, text, hover);
                    for ink in [text, sky, dim] {
                        assert!(
                            contrast(ink, surface) >= 4.5,
                            "theme {theme} ink {ink:x} on {surface:x}"
                        );
                    }
                }
                assert!(contrast(text, hover_fill(accent, bg, hover)) >= 4.5);
                assert!(contrast(ON_DANGER, hover_fill(DANGER, 0, hover)) >= 4.5);
                assert!(contrast(sky, bg) >= 3. && contrast(sky, panel) >= 3.);
            }
        }
    }
}
