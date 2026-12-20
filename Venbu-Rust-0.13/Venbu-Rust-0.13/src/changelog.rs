//! Offline release notes. Keep the newest entry synchronized with Cargo.toml.
use super::{App,egui,tr,ui_shell};
pub const CURRENT:&str=env!("CARGO_PKG_VERSION");
struct Release{version:&'static str,title:(&'static str,&'static str),notes:&'static [(&'static str,&'static str)]}
const RELEASES:&[Release]=&[
 Release{version:"3.4.0",title:("Venbu 3.4.0 — wydajność i stabilność","Venbu 3.4.0 — performance and stability"),notes:&[
 ("GRAJ+ przygotowuje paczki i osadzone biblioteki równolegle. Smart RAM bierze pod uwagę limity aktywnych gier. Odświeżone czasy startu pokazują medianę i odstępy między etapami.","PLAY+ prepares packs and nested libraries concurrently. Smart RAM accounts for other game heaps. Launch history now shows medians and milestone intervals."),
 ("Core dostosowuje budżet przesyłania chunków do czasu klatek. Limit FPS w tle obejmuje też menu. Analiza sesji pokazuje próbki modów przy starcie i sygnały wzrostu pamięci.","Core adapts chunk upload budgets to frame times. Background FPS limits also cover menus. Session analysis adds startup mod samples and memory growth signals."),
 ("Filtrowanie modów po skanowaniu odbywa się w tle. Zminimalizowany launcher pomija rysowanie paneli. Venbu sygnalizuje możliwe konflikty modów i cofa zmiany profilu obrazu po nieudanym starcie.","Initial mod filtering runs off the UI thread. Minimized windows skip panel rendering. Venbu flags possible mod conflicts and rolls back video profile changes after failed startup.")
 ]},
 Release{version:"3.3.9",title:("Venbu 3.3.9 — biblioteki GRAJ+","Venbu 3.3.9 — PLAY+ libraries"),notes:&[
 ("Po starcie gry Venbu przygotowuje w tle osadzone biblioteki modów Fabric dla kolejnej sesji. Zmiana plików lub brak gotowej kopii pozostawia rozpakowanie loaderowi.","After startup Venbu prepares nested Fabric libraries for the next session. If files change or no copy is ready, the loader handles extraction."),
 ("Czasy GRAJ+ pokazują użycie przygotowanych bibliotek. Etapy w logu są sprawdzane co pół sekundy.","PLAY+ timings indicate library reuse. Log milestones are checked every half second.")
 ]},
 Release{version:"3.3.8",title:("Venbu 3.3.8 — szybszy GRAJ+","Venbu 3.3.8 — faster PLAY+"),notes:&[
 ("Po otwarciu gry Venbu przygotowuje w tle osobną kopię paczek i shaderów do 2 GiB, jeśli pozostanie 3 GiB wolnego miejsca. Zmienione paczki są kopiowane od nowa.","After game startup, Venbu prepares a separate copy of packs and shaders up to 2 GiB with 3 GiB of disk space left free. Changed packs are copied again."),
 ("GRAJ+ może użyć sprawdzonej kopii klienta Fabric z tej samej instancji i wersji. Czasy uruchamiania pokazują użyte skróty.","PLAY+ can reuse a verified Fabric client copy from the same instance and version. Launch timings indicate reuse.")
 ]},
 Release{version:"3.3.7",title:("Venbu 3.3.7 — poprawka startu gry","Venbu 3.3.7 — game startup fix"),notes:&[
 ("Wycofaliśmy eksperymentalną pamięć klas Javy. Venbu ignoruje wcześniejsze ustawienie i nie używa utworzonych przez nie archiwów.","Removed the experimental Java class cache. Venbu ignores the old setting and does not use its archives."),
 ("Jeśli Venbu nie potwierdzi okna gry, szczegóły pokazują ostatni rozpoznany etap uruchamiania i nazwę logu.","When the game window cannot be confirmed, details show the last detected startup stage and log filename.")]},
 Release{version:"3.3.6",title:("Venbu 3.3.6 — zwykły start gry","Venbu 3.3.6 — standard game launch"),notes:&[
 ("Rozwiń czas oczekiwania na okno gry, aby sprawdzić etapy startu. Opcjonalna pamięć klas Javy dla GRAJ wymaga Fabric, Javy 21 i G1.","Launch history shows milestones before the game window. The optional PLAY class cache requires Fabric, Java 21 and G1."),
 ("GRAJ korzysta z aktualnego wyniku weryfikacji paczki FPS z wersji 3.3.5, jeśli pliki i ustawienia są zgodne. Mniej powtórnych zapytań do Modrinth.","PLAY reuses a fresh FPS Pack check from 3.3.5 when files and settings match. Fewer duplicate Modrinth requests."),
 ("Przygotowanie profilu Fabric zaczyna się wcześniej. Historia startu osobno pokazuje kontrolę konta, aktualizacje modów i odświeżenie paczki FPS.","Fabric profile preparation starts earlier. Launch history separates account checks, mod updates and FPS Pack refreshes.")]},
 Release{version:"3.3.5",title:("Venbu 3.3.5 — przygotowanie gry","Venbu 3.3.5 — launch preparation"),notes:&[
 ("GRAJ i GRAJ+ mogą przygotować indeks zasobów w trakcie sprawdzania bibliotek. Zweryfikowane dane JSON trafiają bezpośrednio do odczytu.","PLAY and PLAY+ can prepare the asset index during library checks. Cached JSON is parsed directly from the verified bytes."),
 ("Przy większych zestawach modów launcher może odczytywać metadane dwóch archiwów jednocześnie.","For larger mod sets, the launcher can read metadata from two archives at once.")]},
 Release{version:"3.3.4",title:("Venbu 3.3.4 — zasoby gry i biblioteka modów","Venbu 3.3.4 — game assets and mod library"),notes:&[
 ("Szybszy odczyt katalogu wersji i mniej kopiowania metadanych podczas sprawdzania modów. Kontrola Core pomija wyłączone archiwa.","Buffered version catalog reads and less metadata copying during mod checks. Core checks skip disabled archives."),
 ("Równoległy odczyt metadanych dużych zestawów zasobów. Podczas gry launcher ogranicza liczbę wątków skanowania.","Large asset sets use parallel metadata reads with fewer scan threads while playing."),
 ("Gdy lista modów się nie zmienia, launcher zachowuje gotowy widok i grupy modów.","The mod library retains its view and groups when the files have not changed.")]},
 Release{version:"3.3.3",title:("Venbu 3.3.3 — szybsza kopia GRAJ+","Venbu 3.3.3 — faster PLAY+ copies"),notes:&[
 ("GRAJ+ może kopiować paczki zasobów i shadery na dwóch wątkach. Lekka sesja nadal je pomija.","PLAY+ can copy resource packs and shaders on two threads. Light sessions still skip them."),
 ("Historia startu pokazuje osobno ustawienia, paczki z shaderami, mody i finalizację sesji.","Launch history separates settings, packs and shaders, mods and session finalization.")]},
 Release{version:"3.3.2",title:("Venbu 3.3.2 — pomiary i płynność","Venbu 3.3.2 — timings and frame pacing"),notes:&[
 ("Ustawienia → Wydajność: czasy ostatnich 12 uruchomień GRAJ i GRAJ+ w bieżącym oknie launchera.","Settings → Performance: inspect up to 12 recent PLAY and PLAY+ launches in this launcher session."),
 ("Równoległa kontrola większych zestawów modów i wspólny odczyt danych do Smart RAM i Core.","Parallel checks for larger mod sets and shared mod inventory for Smart RAM and Core."),
 ("Poprawiono nadrabianie zaległości przy ładowaniu chunków w trybie jednoosobowym i obliczanie percentyli.","Improved single-player chunk upload catch-up and frame percentile calculations.")]},
 Release{version:"3.3.1",title:("Venbu 3.3.1 — kolejne uruchomienia gry","Venbu 3.3.1 — repeat launches"),notes:&[
 ("Ponowne użycie planu zasobów przy identycznym indeksie gry. Tryb naprawy nadal analizuje indeks od początku.","Reuse asset plans for identical game indexes. Repair mode still parses the index from scratch."),
 ("Menedżer sesji czyta dopisane dane z logu i czeka na zakończenie niepełnych wpisów.","Session Manager reads appended log data and waits for incomplete lines to finish.")]},
 Release{version:"3.3.0",title:("Venbu 3.3 — sesje i wydajność","Venbu 3.3 — sessions and performance"),notes:&[
 ("Narzędzia pokazują sesje, czas działania i ostatnie pomiary Core. Możesz przełączać okna i prosić grę o zamknięcie.","Tools shows running sessions, uptime and the latest Core samples. Switch windows or request game shutdown."),
 ("Wydajność: opcjonalny lekki GRAJ+, pobieranie profilu Fabric w tle i podział zasobów procesora podczas startu.","Performance: optional light PLAY+, background Fabric profile loading and session-aware startup workers."),
 ("Sprawdzanie duplikatów, włączanie zgodnych modów i wskazówki Mixin.","Check duplicates, enable compatible mods and inspect Mixin hints.")]},
 Release{version:"3.2.1",title:("Venbu 3.2.1 — GUI 4.0","Venbu 3.2.1 — GUI 4.0"),notes:&[
 ("Nawigacja u góry i stały dolny pasek GRAJ / GRAJ+ z liczbą sesji.","Top navigation and a persistent PLAY / PLAY+ bar with the active session count."),
 ("Kafelki profili wydajności, przełączniki i podgląd limitu RAM z objaśnieniami.","Performance profile tiles, switches and a RAM limit preview with contextual help.")]},
 Release{version:"3.2.0",title:("Venbu 3.2 — wydajność i sesje","Venbu 3.2 — performance and sessions"),notes:&[
 ("Równoległa weryfikacja gry i bibliotek. GRAJ+ domyślnie pomija wyłączone mody. Możesz włączyć ich kopiowanie w ustawieniach.","Game and library checks run in parallel. PLAY+ skips disabled mods by default. You can include them in settings."),
 ("Smart RAM uwzględnia aktywne sesje. Ekran główny pokazuje limit sterty i czas przygotowania gry.","Smart RAM accounts for active sessions. The dashboard shows the heap limit and launch preparation time."),
 ("Obsługiwane wersje Fabric z Venbu Core ograniczają grę w tle do 30 FPS. W ustawieniach możesz zmienić lub wyłączyć limit.","Supported Fabric versions with Venbu Core default to 30 FPS in the background. Change or disable the cap in settings.")]},
 Release{version:"3.1.3",title:("Venbu 3.1.3 — diagnostyka sesji","Venbu 3.1.3 — session diagnostics"),notes:&[("Zachowuje komunikaty o awariach podczas innych operacji launchera i nadaje priorytet ostatniej awarii przed zwykłym zamknięciem gry.","Preserves crash notifications during other launcher operations and prioritizes the latest abnormal exit over a clean game shutdown.")]},
 Release{version:"3.1.2",title:("Venbu 3.1.2 — RAM i GRAJ+","Venbu 3.1.2 — RAM and PLAY+"),notes:&[("Smart RAM przestrzega ustawionego limitu; lżejsze instancje używają mniejszej sterty.","Smart RAM honors the configured limit; lighter instances use a smaller heap."),("GRAJ+ zachowuje lokalny zapis aktywnego IAS bez eksportowania danych kont.","PLAY+ preserves the active IAS local store without exporting account data.")]},
 Release{version:"3.1.1",title:("Venbu 3.1.1 — stabilność uruchamiania","Venbu 3.1.1 — launch stability"),notes:&[("Pierwsza gra ponownie używa sprawdzonej ścieżki bibliotek natywnych; dodatkowe sesje mają odrębne katalogi.","The first client uses the previous native library location again; additional sessions have separate directories."),("Bezpieczniejsza aktywacja istniejącego okna i koordynacja monitorów procesów.","Safer existing-window activation and process-monitor coordination.")]},
 Release{version:"3.1.0",title:("Venbu 3.1 — wersja rozwojowa","Venbu 3.1 development candidate"),notes:&[("Przenośne pakiety profili i dokładnych wersji modów, podgląd przed importem, bez kont i tokenów.","Portable profile and exact mod-version bundles, preview before import, without accounts or tokens."),("Bezpieczniejszy odczyt danych adaptacyjnego Core.","Safer adaptive Core telemetry reading."),("Historia pomiarów, Smart Guardian i oddzielanie prób optymalizacji.","Measurement history, Smart Guardian and isolated optimization trials."),("Pomiar przygotowania gry, mniej podwójnego odczytu modów i subtelna animacja nawigacji.","Launch preparation timing, fewer duplicate mod reads and subtle navigation animation."),("Nowa autorska grafika startowa, dopracowane motywy, karty, kontrast i interaktywne wykresy; dotychczasowy układ bez zmian.","New original hero artwork, polished themes, cards, contrast and interactive charts; existing layout retained."),("Wiele sesji Minecraft z jednego profilu, jedno okno Venbu i powrót po ostatniej grze.","Multiple Minecraft sessions from one profile, one Venbu window and return after the final game.")]},
 Release{version:"3.0.1",title:("Logowanie Microsoft i trwałe sesje","Microsoft sign-in and persistent sessions"),notes:&[("Oficjalny ekran logowania w przeglądarce bez przepisywania kodu; automatyczne odnawianie zapamiętanej sesji i zaszyfrowany magazyn Windows.","Official browser sign-in without a manual code; automatic renewal for remembered accounts and encrypted Windows storage.")]},
 Release{version:"3.0.0",title:("Interfejs 3.0 – wersja rozwojowa","3.0 interface development build"),notes:&[("Nowa hierarchia ekranu głównego, oszczędniejsza nawigacja, jeden spójny motyw oraz mniej zbędnych obramowań.","New home hierarchy, quieter navigation, a cohesive visual system and fewer unnecessary borders."),("Katalog Modrinth, filtry biblioteki, zatwierdzane plany Smart Repair i panel lokalnych pomiarów FPS.","Modrinth catalog, library filters, confirmed Smart Repair plans and a local performance measurement dashboard."),("Venbu Core 1.5.8: izolacja pomiarów po zmianie limitu FPS, świata i wznowieniu gry.","Venbu Core 1.5.8: isolate timing samples across target changes, world transitions and resume.")]},
 Release{version:"2.9.27",title:("Naprawa metadanych modów","Mod metadata hotfix"),notes:&[("Weryfikacja metadanych osobno dla każdego modloadera, diagnostyka zagnieżdżonych bibliotek Fabric i brak powielania raportów Smart Repair.","Per-loader metadata validation, nested Fabric library diagnostics and non-recursive Smart Repair reports.")]},
 Release{version:"2.9.26",title:("Naprawa diagnostyki modów i nazwy okna","Mod diagnostics and window branding"),notes:&[("Aktywne pliki JAR z błędami metadanych są widoczne w bibliotece; szczegóły pokazują właściwy błąd i umożliwiają wyłączenie pliku bez usuwania.","Active JARs with metadata errors are visible in the library; details show the actual error and allow reversible disabling."),("Nazwy importowanych instancji oraz tytuł okna obsługiwanej gry korzystają z oznaczenia Venbu Launcher.","Imported instance labels and supported game window titles use Venbu Launcher branding.")]},
 Release{version:"2.9.25",title:("Nowy interfejs i Mod Manager","Interface refresh and Mod Manager"),notes:&[("Odświeżona nawigacja, ekran główny i przełączanie zwykłych modów z gry na następne uruchomienie.","Refreshed navigation and home screen; queue ordinary mod enable/disable changes from the game for the next launch.")]},
 Release{version:"2.9.24",title:("Stabilność i kontrola regresji","Stability and regression control"),notes:&[("Cofanie aktualizacji zwykłych modów z bieżącego cyklu po nieudanym starcie, kontrola integralności i rozszerzone testy klienta.","Rollback of ordinary mod updates from the current cycle after failed startup, integrity checks and extended client tests.")]},
 Release{version:"2.9.23",title:("Final Polish","Final Polish"),notes:&[("Dokładniejsza diagnostyka i tryb awaryjny bez zmian paczki FPS, kontrola zgodności i aktualizacji.","More precise crash diagnostics, safe mode without FPS pack changes, compatibility and update checks."),("Test uruchomienia klienta w CI oraz kontrola pomiarów i interfejsu.","Client startup smoke gate, measurement and UI checks.")]},
 Release{version:"2.9.22",title:("Core bez wbudowanego HUD","Core without built-in HUD"),notes:&[("Usunięto wbudowane moduły HUD, edytor, obsługę kliknięć CPS i profile HUD. Lista modów oraz optymalizacje Core pozostają.","Removed built-in HUD modules, editor, CPS input hook and HUD profiles. Read-only mod list and Core optimizations remain.")]},
 Release{version:"2.9.21",title:("Naprawa uruchamiania Minecraft","Minecraft startup hotfix"),notes:&[("Venbu Core 1.5.3: wydzielono pakiet Mixin, poprawiono tryb awaryjny i klasyfikację awarii.","Venbu Core 1.5.3: isolated Mixin package, fixed safe mode and crash classification.")]},
 Release{version:"2.9.20",title:("Kandydat do 3.0","3.0 release candidate"),notes:&[("Kreator pierwszego uruchomienia: logowanie Microsoft, wybór nowej gry lub importu i krótki samouczek.","First Launch Helper: Microsoft sign-in, fresh game or import, and a short tutorial."),("Poprawka kompilacji importu, porządkowanie GUI i lokalizacja.","Import compilation fix, GUI cleanup and localization."),("Ostrożniejsze limity pamięci i wątków, kontrola danych pomiarowych i testy graniczne.","Conservative memory and worker bounds, metric validation and boundary tests."),("Audyt Cargo w CI oraz kontrola instalatora, dokumentacja warunków wydania.","Cargo advisory audit in CI, installer checks and documented release criteria.")]},
 Release{version:"2.9.19",title:("Uproszczony interfejs","GUI cleanup"),notes:&[("Mniej kart i przycisków; wspólne narzędzia diagnostyczne oraz kopie zapasowe.","Fewer tabs and buttons; combined diagnostics and backups."),("Import .mrpack, dwa przyciski importu i uproszczona biblioteka modów.","Local .mrpack import, two import actions and simplified mod library."),("Ustawienia RAM, personalizacja i zasoby; automatyczny zapis ustawień.","RAM settings, customization and resources; automatic settings persistence.")]},
 Release{version:"2.9.18",title:("Finalne poprawki","Final polish"),notes:&[
 ("Szybsze skracanie tekstu, przewijanie długich ustawień i uzupełnione tłumaczenia.","Faster text fitting, scrollable long settings pages and additional translations."),
 ("Mniejsze odpytywanie w tle, walidacja plików przed hashowaniem i poprawki licznika adaptacji.","Reduced background polling, file validation before hashing and adaptive counter safeguards."),
 ("Obsługa wybranych dodatkowych zasobów .mrpack i konfiguracji z blokadą nadpisywania.","Selected .mrpack resource and configuration overrides without overwriting existing files."),
 ("Dokumentacja testów runtime i warunków wydania 3.0.","Runtime test documentation and 3.0 release gates.")]},
 Release{version:"2.9.17",title:("Strona i dokumentacja","Website and documentation"),notes:&[
 ("Dwujęzyczna strona rozwoju Venbu, osobne informacje o wydaniach publicznych i CI.","Bilingual Venbu development site, clear public release and CI distinction."),
 ("Ulepszone metadane, dane strukturalne, mapa strony i odnośniki do pomocy.","Improved metadata, structured data, sitemap and support links.")]},
 Release{version:"2.9.16",title:("Stabilność i instalator","Reliability and installer"),notes:&[
 ("Test integralności zachowanej kopii EXE i odrzucanie zmodyfikowanych potwierdzeń rollbacku.","Validate retained executable and reject modified rollback receipts."),
 ("Rozszerzone testy zgodności polityki Core/JVM oraz reinstalacji i odinstalowania z zachowaniem plików użytkownika.","Expanded Core/JVM policy, reinstall and uninstall user-file preservation tests."),
 ("Spójna lista obsługiwanych wersji Core w autotestach; oficjalne adresy strony i aktualizacji w instalatorze.","Shared Core target list in self-tests; official website and update links in installer.")]},
 Release{version:"2.9.15",title:("Modpacki i zgodność","Modpacks and compatibility"),notes:&[
 ("Podgląd lokalnych plików Modrinth .mrpack i instalacja zgodnych JAR bez nadpisywania modów; paczki z overrides są odrzucane.","Preview local Modrinth .mrpack and install compatible JARs without overwriting mods; packs with overrides are rejected."),
 ("Filtr uszkodzonych metadanych i integracji innych launcherów, ostrzeżenie o modach w Vanilla.","Filter unreadable metadata and foreign launcher integrations; warn about mods in Vanilla."),
 ("Podsumowanie podglądu importu: liczba źródeł, aktywnych modów i wykrytych problemów.","Import preview totals for sources, active mods and detected issues.")]},
 Release{version:"2.9.14",title:("Interfejs i dostępność","Interface and accessibility"),notes:&[
 ("Motywy kart nawigacji, animowane podświetlenie i opcja ograniczenia animacji.","Themed navigation tabs, animated hover and reduced-motion setting."),
 ("Przegląd gotowości do gry, informacja o aktualizacji i skrót do historii powiadomień.","Game readiness, update indicator and notification history shortcut.")]},
 Release{version:"2.9.13",title:("Wydajność i biblioteka zasobów","Performance and asset library"),notes:&[
 ("Smart CPU/GPU: wygaszanie nieaktualnych pomiarów i reset po zmianie celu FPS.","Smart CPU/GPU: expire stale measurements and reset on target FPS changes."),
 ("Smart RAM i Fast Launch: ograniczenie równoległości przy małej dostępnej pamięci.","Smart RAM and Fast Launch: memory-aware parallelism."),
 ("Lokalny menedżer paczek zasobów i shaderów, weryfikacja ZIP bez rozpakowywania.","Local resource pack and shader manager, ZIP validation without extraction."),
 ("Historia zakończonych operacji i rozszerzona diagnostyka sieci.","Recent completed-operation history and expanded network diagnostics.")]},
 Release{version:"2.9.12",title:("Motywy i profile offline","Offline themes and profiles"),notes:&[
 ("Usunięto klienta i backend Venbu Cloud oraz opcje synchronizacji.","Removed Venbu Cloud client, backend and synchronization options."),
 ("Dokładne wersje modów Modrinth z kontrolą SHA-1, podgląd importu oraz eksport ustawień gry i klawiszy bez danych prywatnych.","Exact Modrinth mod versions with SHA-1 checks, import preview and portable game options and keybinds without private data."),
 ("Motywy nawigacji, własna grafika startowa oraz osobny import i eksport motywów.","Navigation themes, custom hero image and standalone theme import/export.")]},
 Release{version:"2.9.11",title:("Profile, motywy i integracje","Profiles, themes and integrations"),notes:&[
 ("Zachowywanie zweryfikowanej poprzedniej wersji EXE i ręczny rollback po aktualizacji.","Retained verified previous executable and manual rollback after an update."),
 ("Własne kolory paneli i akcentów; przenośne listy modów i instalacja przez Modrinth.","Custom panel and accent colors; portable mod lists and Modrinth installation."),
 ("Instalacja CurseForge z wymaganymi zależnościami i weryfikacją SHA-1; klient opcjonalnej usługi synchronizacji profili.","CurseForge installation with required dependencies and SHA-1 verification; optional profile synchronization client.")]},
 Release{version:"2.9.10",title:("Smart FPS i integracje","Smart FPS and integrations"),notes:&[
 ("Smart FPS: wybór celu adaptacji Core od 30 do 360 FPS lub tryb automatyczny.","Smart FPS: choose a Core adaptation target from 30 to 360 FPS or automatic mode."),
 ("Fast Launch: liniowe usuwanie duplikatów ścieżek bibliotek i plików natywnych.","Fast Launch: set-based deduplication of library and native paths."),
 ("Smart Repair: próba cofnięcia zmian po nieudanym przełączeniu moda.","Smart Repair: attempts to roll back earlier changes if a mod toggle fails."),
 ("Opcjonalne wyszukiwanie CurseForge z własnym zatwierdzonym kluczem API; ręczne migawki profilu w folderze synchronizowanym.","Optional CurseForge search with an approved API key; manual profile snapshots in a synchronized folder.")]},
 Release{version:"2.9.9",title:("Profile i odzyskiwanie","Profiles and recovery"),notes:&[
 ("Eksport i import przenośnych ustawień profilu bez kont, tokenów i ścieżek lokalnych.","Import/export portable profile settings without accounts, tokens or local paths."),
 ("Cztery warianty akcentów kontrolek i zapamiętywanie wybranego motywu.","Four control accent variants with persistent selection."),
 ("Opcjonalne zbiorcze aktualizacje zwykłych modów Modrinth w instancjach Venbu, z kopią i kontrolą zależności.","Optional bounded updates of ordinary Modrinth mods in Venbu-owned instances with dependency checks and backups."),
 ("Diagnostyka awarii po uruchomieniu, odwracalne wyłączanie zwykłych modów i ostrożniejszy dobór początkowej pamięci JVM.","Post-launch crash diagnostics, reversible disabling of ordinary mods and headroom-aware initial JVM heap.")]},
 Release{version:"2.9.8",title:("Stabilność i pomiary","Stability and metrics"),notes:&[
 ("Crash Analyzer: dodatkowe wskazówki dla błędów DNS, miejsca na dysku i parametrów JVM.","Crash Analyzer: extra guidance for DNS, disk space and JVM argument failures."),
 ("Smart Mod Resolver: sprawdzanie zależności względem wybranego modloadera.","Smart Mod Resolver: dependency checks against the selected mod loader."),
 ("Frame Stabilizer: wykrywanie powtarzających się dużych skoków frametime nawet przy wysokim FPS; reset budżetu chunków po wyłączeniu.","Frame Stabilizer: detects repeated severe hitches at high FPS; chunk budget resets on disarm."),
 ("Benchmark: porównanie średniego p95 i 1% low dla zgodnych kontekstów sesji.","Benchmark: compare average window p95 and 1% low for matching session contexts.")]},
 Release{version:"2.9.7",title:("Co nowego?","What's new?"),notes:&[
 ("Nowe okno zmian po pierwszym uruchomieniu wersji. Przycisk obok numeru wersji pozwala otworzyć historię ponownie.","A release notes window on first launch of each version. Reopen the history using the button next to the version.") ]},
 Release{version:"2.9.6",title:("Import, naprawy i zarządzanie","Import, repair and management"),notes:&[
 ("Smart Import: podgląd konfliktów, wybór danych i uzupełnianie istniejących instancji.","Smart Import: conflict preview, data selection and non-overwriting additions to existing instances."),
 ("Smart Repair: odwracalne wyłączanie rozpoznanych niezgodnych modów z kopią przed naprawą.","Smart Repair: reversible disabling of recognized incompatible mods, backed up before changes."),
 ("Smart Backup: odtwarzanie kopii jako niezależnej instancji.","Smart Backup: restore snapshots as independent instances."),
 ("Server Manager: ulubione, ping statusu i Quick Play dla Minecraft 1.20+.","Server Manager: favorites, status ping and Quick Play for Minecraft 1.20+."),
 ("Cofanie aktualizacji zwykłych modów z manifestem kopii i weryfikacją SHA-1.","Roll back ordinary mod updates with a backup manifest and SHA-1 verification.")]},
 Release{version:"2.9.1",title:("Personalizacja HUD","HUD customization"),notes:&[
 ("Przezroczysty Inventory HUD 3×9 oraz pionowy Armor HUD przy hotbarze.","Transparent 3×9 Inventory HUD and vertical Armor HUD next to the hotbar."),
 ("Osobne ustawienia pozycji, skali, kolorów, tła i szczegółów każdego modułu; wyłączalne logo Venbu.","Independent position, scale, colors, background and detail settings for each module; optional Venbu logo.")]},
 Release{version:"2.9.0",title:("Fast Launch 2.0","Fast Launch 2.0"),notes:&[
 ("Równoległa weryfikacja bibliotek, mniej powtarzanych skanów modów i pomiary etapów startu.","Parallel library verification, fewer repeated mod scans and launch stage timings."),
 ("Ograniczenie zbędnych pomiarów i alokacji podczas renderowania HUD.","Reduced unnecessary measurement and allocation during HUD rendering.")]},
 Release{version:"2.8.3",title:("Venbu Mod Manager","Venbu Mod Manager"),notes:&[
 ("Menu pod prawym Shiftem, moduły HUD i edytor, profile serwerów oraz lista załadowanych modów.","Right Shift menu, HUD modules and editor, server profiles and loaded mod list.")]},
 Release{version:"2.8.2",title:("Diagnostyka i import","Diagnostics and import"),notes:&[
 ("Dokładniejsze komunikaty Smart Repair, wybór źródeł do scalenia i subtelne animacje przycisków.","More precise Smart Repair diagnostics, selected-source merging and subtle button animations.")]},
 Release{version:"2.8.1",title:("Spójne okno launchera","Integrated launcher window"),notes:&[
 ("Własny pasek okna oraz dokładne instrukcje rozwiązywania konfliktów integracji innych launcherów.","Custom window controls and detailed instructions for resolving foreign launcher integration conflicts.")]},
];
fn version_key(v:&str)->Option<(u32,u32,u32)>{
 let mut p=v.split('.');let key=(p.next()?.parse().ok()?,p.next()?.parse().ok()?,p.next()?.parse().ok()?);p.next().is_none().then_some(key)
}
pub fn should_show(seen:&str)->bool{seen!=CURRENT}
fn visible(release:&Release,seen:&str,all:bool)->bool{
 all||release.version==CURRENT||version_key(seen).zip(version_key(release.version)).is_some_and(|(old,new)|new>old)||seen.is_empty()
}
fn localized(pair:(&'static str,&'static str),polish:bool)->&'static str{if polish{pair.0}else{pair.1}}
pub fn show(app:&mut App,ctx:&egui::Context){
 if !app.changelog_open||!app.cfg.onboarding_done||app.update_ack.is_some()||app.update_busy||app.sessions.active()>0||app.sessions.preparing(){return}
 let mut open=true;let mut dismiss=false;let polish=app.cfg.language==super::i18n::Language::Pl;
 let size=ctx.screen_rect().size();let width=(size.x-64.).clamp(240.,620.);let height=(size.y-220.).clamp(100.,430.);
 egui::Window::new(tr("Co nowego?")).id(egui::Id::new("venbu-changelog")).open(&mut open)
  .anchor(egui::Align2::CENTER_CENTER,egui::Vec2::ZERO).collapsible(false).resizable(false).default_width(width).show(ctx,|ui|{
   ui.set_width(width);
   ui.horizontal(|ui|{
    ui.image((app.logo.id(),egui::vec2(48.,48.)));
    ui.vertical(|ui|{ui.label(egui::RichText::new(format!("VENBU {CURRENT}")).size(24.).strong().color(ui_shell::GOLD));ui.label(tr("Historia aktualizacji"));});
   });
   ui.separator();
   egui::ScrollArea::vertical().id_salt("release-notes").max_height(height).show(ui,|ui|{
    for release in RELEASES.iter().filter(|r|visible(r,&app.cfg.last_seen_changelog,app.changelog_all)){
     ui.label(egui::RichText::new(format!("{} · {}",release.version,localized(release.title,polish))).size(17.).strong().color(ui_shell::GOLD));
     for note in release.notes{ui.label(format!("• {}",localized(*note,polish)));}
     ui.add_space(6.);ui.separator();
    }
   });
   ui.horizontal(|ui|{
    if !app.changelog_all&&ui.small_button(tr("Pokaż starsze wersje")).clicked(){app.changelog_all=true;}
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
     if ui.add(egui::Button::new(egui::RichText::new(tr("Rozumiem")).strong().color(egui::Color32::BLACK)).fill(ui_shell::GOLD).min_size(egui::vec2(115.,32.))).clicked(){dismiss=true;}
    });
   });
  });
 if dismiss||!open{
  let previous=std::mem::replace(&mut app.cfg.last_seen_changelog,CURRENT.to_owned());
  if previous!=CURRENT{app.save();if app.settings_error.is_some(){app.cfg.last_seen_changelog=previous;}}
  app.changelog_open=false;app.changelog_all=false;
 }
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn version_change_is_detected(){assert!(should_show(""));assert!(should_show("2.8.1"));assert!(!should_show(CURRENT));}
 #[test]fn release_notes_match_build(){assert_eq!(RELEASES[0].version,CURRENT);assert!(RELEASES.windows(2).all(|p|version_key(p[0].version)>version_key(p[1].version)));assert!(RELEASES.iter().all(|r|!r.notes.is_empty()));}
 #[test]fn upgrades_show_intermediate_releases(){let versions=RELEASES.iter().filter(|r|visible(r,"2.9.0",false)).map(|r|r.version).collect::<Vec<_>>();assert_eq!(versions.first().copied(),Some(CURRENT));let historical=versions.iter().copied().filter(|v|version_key(v)<=version_key("3.1.3")).collect::<Vec<_>>();assert_eq!(historical,["3.1.3","3.1.2","3.1.1","3.1.0","3.0.1","3.0.0","2.9.27","2.9.26","2.9.25","2.9.24","2.9.23","2.9.22","2.9.21","2.9.20","2.9.19","2.9.18","2.9.17","2.9.16","2.9.15","2.9.14","2.9.13","2.9.12","2.9.11","2.9.10","2.9.9","2.9.8","2.9.7","2.9.6","2.9.1"]);assert!(RELEASES.iter().all(|r|visible(r,CURRENT,true)));}
 #[test]fn upgrading_from_3_1_2_includes_hotfix(){let versions=RELEASES.iter().filter(|r|visible(r,"3.1.2",false)).map(|r|r.version).collect::<Vec<_>>();assert_eq!(versions.first().copied(),Some(CURRENT));assert!(versions.contains(&"3.1.3"));assert!(!versions.contains(&"3.1.2"));}
}
