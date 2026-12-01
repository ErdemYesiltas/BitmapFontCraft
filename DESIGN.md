# BitmapFontCraft — tasarım dokümanı

> Webfont'tan bitmap font üreten tek amaçlı bir araç. Kurulu ya da eklenen bir fontu seçiyorsun, stilini ayarlıyorsun, BMFont olarak paketliyorsun. Herhangi bir motora, framework'e ya da şirket kütüphanesine bağlı değil. StudioCraft ekosisteminde Spine Studio ile aynı modelde çalışan, yerel kaynaklı (`source: "local"`) bir Craft editörü.
>
> Durum: 0.1 kodda · 2026-12-01 · id: `bitmapfontcraft` · belge: `.bfcraft`

---

## 1. Kapsam

```
font listesi ──▶ font seç ──▶ stil ayarla ──▶ canlı önizleme ──▶ ZIP (.fnt + PNG)
 (kurulu + eklenen)            (karakter seti, dolgu,  (dışa aktarılacak
                                kontur, gölge, atlas)   .fnt'den çizilir)
```

| Var | Yok (bilerek) |
| --- | --- |
| Kurulu ve eklenen fontların listesi, arama | Webfont önizleme ekranı, şelale, metrik katmanı |
| Karakter seti, boyut, dolgu, kontur, gölge, kerning, atlas ayarları | Glif tarayıcı, font bilgi paneli |
| Dışa aktarılacak dosyadan çizilen canlı önizleme ve atlas görünümü | Webfont dışa aktarma (alt küme, WOFF2) |
| BMFont paketleme (ZIP) | Motora özel biçimler ve ayarlar |
| `.bfcraft` proje belgesi (font + ayarlar) | |
| Lisans uyarısı (`fsType` gömmeyi kısıtlıyorsa) | |

**Tasarım ilkesi: tarafsız çıktı.** Uygulamada hiçbir motor ya da render kütüphanesi yok. Çıktı BMFont ailesi. Motorlara özel ince ayarlar ileride kullanıcının kaydettiği **çıktı profilleri** olacak, uygulamaya gömülmeyecek.

---

## 2. Ekosisteme nasıl oturuyor

BitmapFontCraft, Spine Studio gibi launcher'ın içine gömülen yerel bir web paketi. Aynı build'den bağımsız bir `BitmapFontCraft.app` de çıkıyor.

```
BitmapFontCraft/ (bu repo)                studiocraft-launcher/app
┌──────────────────────────┐   build.mjs   ┌───────────────────────────────────────────────┐
│ src/  (React 19, Canvas) │ ────────────▶ │ target/craft-apps/bitmapfontcraft-web-0.1.0/   │
│ build.mjs  (esbuild)     │               │   index.html, bitmapfontcraft.js, .css         │
│ Info.plist (sürüm)       │               └───────────────┬───────────────────────────────┘
└──────────────────────────┘                               │ package-macos.sh kopyalar
                                                           ▼
             StudioCraft.app/Contents/Resources/CraftApps/bitmapfontcraft-web-0.1.0/
                                                           │
                    AssetServer (tiny_http, 127.0.0.1:48377, yalnız GET/HEAD)
                                                           │
                                 WKWebView sekmesi  ◀──────┘
```

### 2.1 Launcher ile sözleşme (kodda okuduklarım)

| Konu | Launcher ne yapıyor | Uygulamanın uyması gereken |
| --- | --- | --- |
| **Paket konumu** | `craft_apps::installed()` → `CraftApps/<id>-web-<version>/index.html` | Build çıktısı `bitmapfontcraft-web-<version>/`, kökte `index.html` |
| **Sunucu** | `AssetServer`, yalnız GET/HEAD, COOP/COEP yok (`craft_apps.rs:92`) | `SharedArrayBuffer` yok → threaded wasm yok |
| **Port / origin** | Uygulamaya göre sabit port (`main.rs:88-96`), sonraki boş: **48377** | Sabit port, yoksa origin ve tarayıcı depolaması değişir |
| **Dosya teslimi** | Proje dosyası base64 okunur, ilk `<canvas>`'a (yoksa `body`) sahte `drop` atılır (`studio_web.m:325-360`) | `window` üzerinde native `drop` dinleyicisi şart (`App.tsx`) |
| **Boyut sınırı** | Teslim edilen dosya ≤ **32 MB** | 24 MB üstü belgede uyarı |
| **Kaynak yolu** | Sayfaya yalnız `File` (ad + bayt) gelir | `.bfcraft` font baytlarını gömer |
| **Kaydetme** | `<a download>` → `NSSavePanel` (proje klasöründe), aynı anda tek panel | Çok dosyalı çıktı tek ZIP |
| **Kalıcılık** | Çalışma alanı başına data store, `STUDIOCRAFT_STATE_PATH` varsa kalıcı değil | `localStorage` sadece tema/dil. Kalıcı her şey belgede |

### 2.2 Launcher'da değişecek yerler (kayıt)

- [ ] `app/craft-apps.json`: `{"id":"bitmapfontcraft","title":"BitmapFontCraft","version":"0.1.0","source":"local"}`
- [ ] ⚠️ Sürüm iki yerde yaşıyor. Launcher'ın `craft-apps.json`'u ile bu reponun `Info.plist`'i eşit olmalı, yoksa sekme "web dosyaları bulunamadı" der
- [ ] `app/package-macos.sh`: `BITMAPFONTCRAFT_PATH` ile `node "$DIR/build.mjs" target/craft-apps/bitmapfontcraft-web-$VERSION` (Spine bloğunun kopyası)
- [ ] `src/main.rs:94`: `"bitmapfontcraft" => 48377`
- [ ] `src/main.rs:1000`: exe adı kontrolü sadece `spine-studio` için yazılmış. `source: "local"` olan her id'ye genelleştir
- [ ] "Spine Studio" başlık eşleşmeleri: `src/main.rs:222`, `src/main.rs:272`, `src/project_view.rs:205`, `src/suite.rs:106`. Tek bir yerel id ↔ başlık tablosuna çevir
- [ ] `src/catalog_view.rs:66` civarı: kategori, açıklama, ikon (öneri: "Fotoğraf ve tasarım", "Fonttan bitmap font üret.")
- [ ] `src/model.rs:50`: araç açıklaması
- [ ] `src/project_view.rs:168`: uzantı yönlendirmesi `"ttf" | "otf" | "woff" | "woff2" | "bfcraft" => "bitmapfontcraft"`
- [ ] `studiocraft-superapp/app/craft-apps.json`: superapp da gösterecekse aynı kayıt

### 2.3 Launcher'da değişecek yerler (kurulu fontlar köprüsü)

WebKit, Mac'te kurulu fontları JavaScript'e listelemiyor. Local Font Access API'si yalnız Chromium'da var. Bu yüzden kurulu fontlar launcher'ın asset sunucusundan gelecek. **İstemci tarafı 0.1'de hazır** (`src/fonts/system.ts`), launcher tarafı ayrı bir iş.

| Uç nokta | Yanıt |
| --- | --- |
| `HEAD /__system-fonts/index.json` | 200 → sayfa köprüyü kullanır. 404 → köprü yok |
| `GET /__system-fonts/index.json` | `[{ "id": "…", "family": "Arial", "style": "Regular", "postscriptName": "ArialMT" }]`, TTC'de yüz başına bir kayıt |
| `GET /__system-fonts/<id>` | Font dosyasının baytları (TTC'nin tamamı, sayfa yüzü PostScript adıyla seçer) |

- Kaynak klasörler: `/System/Library/Fonts`, `/Library/Fonts`, `~/Library/Fonts`. Adlar CoreText'ten ya da `ttf-parser` crate'iyle okunur.
- `id` dosya yolu değil, sunucunun tuttuğu tablonun anahtarı olmalı. Sunucu yalnız o tablodaki dosyaları verir (path traversal yok, mevcut `asset_path` kuralı gibi).
- Köprü yoksa ve sayfa Chromium'da açıksa istemci Local Font Access'e düşer (izin ister).

İstemci tarafını dev sunucusunda sahte bir `__system-fonts` klasörüyle denedim: liste geliyor, TTC içinden doğru yüz PostScript adıyla seçiliyor.

---

## 3. Ekran

```
┌─ BitmapFontCraft ─ [Aç] [Kaydet] ─────────────────────────────────────── ☀/☾  TR/EN ┐
├────────────────────┬──────────────────────────────────────────┬────────────────────┤
│ 🔍 Font ara        │ [önizleme metni……]  [100%] [Koyu]        │ DIŞA AKTAR         │
│ EKLENEN FONTLAR    │ ┌──────────────────────────────────────┐ │ Arial Regular      │
│ ● Arial Regular    │ │ Hello World 0123456789               │ │ Dosya adı [font]   │
│ KURULU FONTLAR     │ └──────────────────────────────────────┘ │ [ZIP dışa aktar]   │
│ [Listele]          │ font.png 512×256                         │ 95 glif · 1 sayfa  │
│   American Typ…    │ ┌──────────────────────────────────────┐ │ KARAKTER SETİ      │
│   Arial            │ │ atlas (üzerine gel → glif bilgisi)   │ │ BOYUT · STİL       │
│                    │ └──────────────────────────────────────┘ │ ATLAS              │
└────────────────────┴──────────────────────────────────────────┴────────────────────┘
```

**Font listesi**
- *Eklenen fontlar:* Aç ile ya da sürükle-bırak ile gelen TTF/OTF/WOFF/WOFF2/TTC dosyaları. TTC'nin her yüzü ayrı satır.
- *Kurulu fontlar:* "Listele" ile köprüden ya da Local Font Access'ten gelir. Bir font yalnız seçildiğinde yüklenir ve önbelleğe alınır.
- Arama iki listeyi birden süzer.

**Ayarlar**

| Grup | Ayarlar |
| --- | --- |
| Karakter seti | Hazır setler: ASCII, Rakamlar, Rakamlar ve işaretler, Latin-1, Latin Extended-A, Türkçe, Kiril, Yunan. Unicode aralıkları (`U+0020-007E`), ek karakterler |
| Boyut | Font boyutu (px), satır aralığı, supersampling 1×/2×/4× |
| Stil | Dolgu rengi, kontur (kalınlık, renk, `round`/`miter`/`bevel`), gölge (X, Y, bulanıklık, renk, opaklık), fonttan kerning |
| Atlas | En büyük sayfa (256–4096), padding, spacing, 2'nin kuvveti, çok sayfa |

**Uyarılar:** fontta olmayan karakterler, atlas taşması, tek glifin atlastan büyük olması, kerning sınırı, lisans kısıtı.

---

## 4. Teknik mimari

### 4.1 Yığın

| Katman | Seçim | Not |
| --- | --- | --- |
| UI | React 19.3 + lucide-react | Spine Studio ile aynı |
| Çizim | Canvas 2D (`Path2D`) | Motor yok |
| Font ayrıştırma | fontkit 2.0.4 | TTF/OTF(CFF)/WOFF/WOFF2/TTC, GPOS kerning, glif path'leri |
| Paketleme | maxrects-packer 2.7.4 | |
| ZIP | fflate 0.8.3 | |
| Şema | zod 4 | `.bfcraft` ve ayar doğrulama |
| Build | esbuild 0.28, `target: safari17`, IIFE | Paketlenen her bağımlılığın lisansı `licenses/` altına kopyalanır |

Paket boyutu yaklaşık 1,1 MB. Büyük kısmı fontkit'in Unicode verisi.

### 4.2 Glif çizimi

fontkit glif path'i → `Path2D` → Canvas 2D. Önce supersampled bir katmana kontur, ardından dolgu çiziliyor. Sonra katman küçültülerek son glif görüntüsüne aktarılıyor, gölge de bu aşamada tek seferde atılıyor. Glif kutusu path'in bbox'ından hesaplanıyor ve kontur, gölge ve padding kadar büyütülüyor. Miter konturda köşe uzunluğu `miterLimit = 2` ile sınırlanıyor ve kenar payı buna göre ayrılıyor.

### 4.3 Ara model ve dışa aktarıcılar

```ts
interface BitmapFontData {
  info: { face: string; size: number; bold: boolean; italic: boolean; padding: [number, number, number, number]; spacing: [number, number] };
  common: { lineHeight: number; base: number; scaleW: number; scaleH: number };
  pages: { id: number; file: string }[];
  chars: { id: number; x: number; y: number; width: number; height: number; xoffset: number; yoffset: number; xadvance: number; page: number }[];
  kernings: { first: number; second: number; amount: number }[];
}

interface Exporter {
  id: string;
  extension: string;
  write(data: BitmapFontData): string;
  read(source: string): BitmapFontData;   // önizleme bunu kullanıyor (round-trip)
}
```

0.1'de yalnız `bmfontText` var. Önizleme, dışa aktarılacak `.fnt`'yi yazıp geri okuyor ve ondan çiziyor. Yani önizlemede gördüğün şey dosyada yazan veri.

### 4.4 Modüller

```
src/
  main.tsx, App.tsx       kabuk, font listesi, window drop dinleyicisi, aç/kaydet, tema, dil
  i18n.ts, locales/       en.json + tr.json
  styles.css, ui/fields.tsx
  document.ts             .bfcraft aç/kaydet, ZIP, download()
  fonts/
    load.ts               bayt → fontkit (TTC yüzü index ya da PostScript adıyla)
    system.ts             kurulu fontlar: StudioCraft köprüsü ya da Local Font Access
    embedding.ts          OS/2 fsType → lisans uyarısı
  bitmap/
    settings.ts           zod şeması + varsayılanlar
    charset.ts            hazır setler, Unicode aralıkları
    rasterize.ts          path → canvas, kontur, gölge, supersampling
    kerning.ts            çift başına önbellekli kerning
    generate.ts           çizim → maxrects → sayfalar + BitmapFontData
    model.ts, exporters/bmfontText.ts, render.ts
    BitmapView.tsx        üretim hook'u, önizleme, atlas
    BitmapInspector.tsx   ayarlar, dışa aktarma, uyarılar
```

### 4.5 Performans

- Üretim ana thread'de, 150 ms debounce ile.
- 📊 Ölçüm (Chromium, Arial): 319 karakter (~100 bin kerning çifti) ilk üretimde ana thread'i ~1,2 sn durdurdu. Bu yüzden kerning sınırı 320 karakter. Kerning çift başına önbellekte, yani stil değişikliği ya da yeni karakter yalnız eksik çiftleri hesaplatıyor.
- Sonra: üretimi parçalara bölmek ya da worker + `OffscreenCanvas` (WebKit'te spike).

---

## 5. Dosyalar

### 5.1 `.bfcraft` belgesi

Bir bitmap font projesi: kaynak font (gömülü, sekme dosya yolu görmüyor), ayarlar ve önizleme metni.

```jsonc
{
  "formatVersion": 1,
  "font": { "name": "AmericanTypewriter-Bold", "face": 2, "sha256": "…", "data": "<base64, dosyanın tamamı>" },
  "settings": {
    "name": "title-font",
    "charset": { "presets": ["ascii", "turkish"], "ranges": "U+20AC", "extra": "" },
    "size": 48, "lineSpacing": 1, "supersample": 2,
    "fill": { "color": "#ffffff" },
    "stroke": { "width": 3, "color": "#1a1f3a", "join": "round" },
    "shadow": { "enabled": true, "x": 0, "y": 3, "blur": 4, "color": "#000000", "alpha": 0.5 },
    "kerning": true,
    "atlas": { "maxSize": 1024, "pot": true, "padding": 1, "spacing": 1, "multiPage": false }
  },
  "previewText": "Hello World 0123456789"
}
```

Kurulu bir fonttan kaydedilen belge, açıldığında o fontu "Eklenen fontlar"a koyar. Yani belge başka bir makinede de aynı sonucu verir.

### 5.2 Dışa aktarma (ZIP)

```
title-font.zip
├── title-font.fnt     BMFont metin
└── title-font.png     (çok sayfada title-font_0.png, _1.png…)
```

`page file=` adları görece ve ZIP'teki PNG'lerle birebir eşleşiyor.

---

## 6. Uyumluluk testi

Çıktının gerçekten standart olduğunu kanıtlamak için ayrı bir `compat/` klasöründe aynı ZIP'i birkaç bağımsız BMFont yükleyicisiyle açıp BitmapFontCraft önizlemesiyle karşılaştıracağız. Örnek tüketiciler: PixiJS, Phaser, Godot, libGDX. Bu yalnız bir test listesi, uygulamada bu motorlara bağımlılık yok. Hangi tüketicinin hangi biçimi okuduğu testte doğrulanacak.

---

## 7. Sürüm planı

| Sürüm | Kapsam | Bitti sayılır, eğer… |
| --- | --- | --- |
| **0.1** (kodda) | Eklenen fontlar, kurulu fontların istemci tarafı, karakter seti, dolgu, kontur, gölge, kerning, maxrects, BMFont metin + PNG ZIP, round-trip önizleme, `.bfcraft`, lisans uyarısı | Launcher kaydı (§2.2) yapıldığında StudioCraft'ta proje klasöründen bir `.ttf` tıklanınca sekmede açılıyor. Üretilen ZIP en az iki bağımsız tüketicide önizlemeyle aynı görünüyor |
| **0.2** | Launcher kurulu fontlar köprüsü (§2.3), gradyan dolgu, dış parlama, BMFont XML + JSON, ölçek varyantları (1×, 0.5×…), sabit genişlikli rakamlar, metin dosyalarından karakter toplama, çıktı profilleri | |
| **0.3** | MSDF/SDF, BMFont binary, worker'da üretim | |

---

## 8. Açık kararlar

| # | Soru | Önerim |
| --- | --- | --- |
| 1 | Projeye doğrudan yazma (Kaydet paneli olmadan) | Launcher'a ayrı bir köprü gerekiyor. Şimdilik ZIP + Kaydet paneli |
| 2 | MSDF | 0.3, tek iş parçacıklı msdfgen wasm ile. Önce spike |
| 3 | Motora özel biçimler | Uygulamaya gömülmesin, dışa aktarıcı arayüzüyle ileride eklenebilir |

---

## 9. Riskler

| Risk | Önlem |
| --- | --- |
| Her şey yalnız Chromium'da test edildi, gerçek host WKWebView | İlk StudioCraft çalıştırmasında `drop` teslimini, indirmenin kaydetme paneline gitmesini ve `crypto.subtle`'ı kontrol et |
| 32 MB teslim sınırı + base64 şişmesi | 24 MB üstünde uyarı. Ayrıca belge yalnız seçili fontu tutuyor |
| Köprü yokken `HEAD` sondası konsola bir 404 yazıyor | Zararsız. Köprü gelince kaybolur |
| BMFont tüketicileri arasında `yoffset`/`base`/padding yorum farkı | §6 uyumluluk testi, farklar çıktı profilleriyle çözülür |
| Font lisansı | Kısıtlı `fsType`'ta dışa aktarma panelinde uyarı |
