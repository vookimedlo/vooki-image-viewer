# VookiImageViewer

Lehký prohlížeč obrázků pro Windows, macOS a Linux, napsaný v Rustu.
Nahrazuje původní verzi v C++ a Qt.

| Složka | Obsah |
|---|---|
| `solidcraft-ui/` | aplikace: rozhraní v egui se sadou komponent SolidCraftu |
| `core/` | jádro bez rozhraní: formáty, metadata, animace, zoom, příkazy, nastavení |
| `packaging/` | instalátor pro Windows, aplikace pro macOS, balíčky DEB a RPM |
| `src/` | starší prototyp rozhraní nad winio, dál se nevyvíjí |

## Spuštění

```powershell
cargo run --release --manifest-path solidcraft-ui/Cargo.toml -- "C:\cesta\k\obrazku.jpg"
```

Bez argumentu se otevře složka Obrázky. Argumentem může být i složka.
Nastavení je v `%APPDATA%\VookiImageViewer\settings.json`, na macOS
v `~/Library/Application Support`, na Linuxu v `~/.config`.

## Testy

```powershell
cargo test -p vooki-core
```

```powershell
cargo test --manifest-path solidcraft-ui/Cargo.toml
```

Testy rozhraní procházejí celou aplikaci bez okna i grafické karty.

Dekodéry se dají porovnat se vzorky projektu
[KImageFormats](https://invent.kde.org/frameworks/kimageformats). Proměnná
`VOOKI_KDE` ukazuje na jeho složku `autotests`:

```powershell
cargo test -p vooki-core kde_samples -- --ignored --nocapture
```

## Balíčky

Výsledky se ukládají do složky `dist`. Číslo verze je v `solidcraft-ui/Cargo.toml`.

| Systém | Příkaz | Potřebuje |
|---|---|---|
| Windows | `packaging/windows/build.ps1 -Arch x64` nebo `arm64` | WiX 7 s rozšířením `WixToolset.UI.wixext` |
| macOS | `packaging/macos/build.sh` | Xcode, oba cíle `apple-darwin` v rustupu |
| Linux | `packaging/linux/build.sh` | `cargo-deb`, `cargo-generate-rpm` |

Instalátor pro Windows má stejný identifikátor jako verze s Qt, takže ji nahradí.
Musí ale mít vyšší číslo verze, například `2027.1.15`.

Na GitHubu balíčky sestavuje `.github/workflows/build.yml`. Pro značku verze
připraví i koncept vydání.

## Omezení

- U snímků RAW se zobrazí náhled uložený fotoaparátem.
- Barevné profily se použijí u PSD v CMYK, HEIC, AVIF a JPEG XL, jinde ne.
- PSD uložené bez volby „Maximalizovat kompatibilitu“ se nezobrazí, vrstvy se neskládají.

Převzatý kód a jeho licence popisuje `solidcraft-ui/vendor/README.md`.
