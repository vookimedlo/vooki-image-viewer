# Převzatý kód

Rozhraní SolidCraftu není na crates.io a stojí na vlastních úpravách egui, proto
je potřebná část zkopírovaná sem.

- Zdroj: <https://github.com/tangency-labs/solidcraft>
- Revize: `1cc827a82349371818ca5244607ddec9c61839ea` (30. 12. 2026, verze 0.78.0)

## Co je převzaté

| Složka | Obsah | Licence |
|---|---|---|
| `solidcraft/crates` | sada komponent `ui-kit` a knihovny, na kterých závisí | MIT nebo Apache-2.0 |
| `solidcraft/solidcore` | geometrické knihovny, které sada vyžaduje | Apache-2.0, viz `LICENSE`, `NOTICE` a `ATTRIBUTION.md` |
| `solidcraft/look/themes` | barevné motivy | MIT nebo Apache-2.0 |
| `solidcraft/look/fonts` | IBM Plex Sans a Mono | SIL OFL 1.1, `OFL.txt` u písem |
| `egui` | egui 0.38.1 s úpravami SolidCraftu | MIT nebo Apache-2.0 |
| `winit` | winit s úpravami SolidCraftu, bez nich se jeho egui nepřeloží | Apache-2.0 |

Kořenový `solidcraft/Cargo.toml` je zkrácený, zůstaly v něm jen potřebné závislosti.

## Vlastní změny

Jediná změna je v `winit/src/platform_impl/macos/app_state.rs`: soubory otevřené
z Finderu (`application:openFiles:`) dostane aplikace jako soubory přetažené do okna.
Při aktualizaci winitu je potřeba ji přenést.

## Co převzaté není

- **Ikony, logo a jméno SolidCraftu.** Podle `LICENSE-BRAND` je smí jiný program
  použít jen s písemným svolením. Prohlížeč má vlastní ikony v `src/icons.rs`.
- **Motiv `solidcraft-95`** leží mezi soubory, ale aplikace ho nenabízí, protože
  nese jméno značky.
- **Oprava wgpu** pro starší ovladače Intelu s Vulkanem. SolidCraft ji bere z gitu,
  tady se používá wgpu z crates.io.
