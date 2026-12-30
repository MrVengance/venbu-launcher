# Venbu Blood 0.1.0 – Windows x64 Preview

Ta gałąź zawiera eksperymentalną wersję hybrydową Venbu 3.4.0.
Skrypt prepare.py stosuje zmiany wyłącznie w kopii roboczej do kompilacji.
Sam cargo build w oryginalnym katalogu bez tego kroku buduje zwykłe Venbu.

## Co działa w jakim języku

* main.blood oblicza stertę JVM, limity pracowników i opcje GC.
* bridge.rs przekazuje modułowi Blood wyłącznie parametry liczbowe i porównuje wynik Xms/Xmx z algorytmem 3.4.0. Brak planera lub rozbieżność zatrzymuje start.
* Rust zachowuje GUI eframe, logowanie, zarządzanie instancjami, pobieranie, wykrywanie aktywnych sesji, wybór GC i uruchamianie gry. Moduły Fabric oraz agent JVM pozostają w Javie.
* Pliki programu znajdują się w %LOCALAPPDATA%/Programs/VenbuBlood, dane w %LOCALAPPDATA%/VenbuBlood. Brak automatycznej migracji kont. Aktualizacje zwykłego Venbu są wyłączone w wydaniu Blood.
* Po instalacji uruchom skrót Venbu Blood. VenbuBlood.exe to pomocniczy program konsolowy. Główny plik to VenbuBloodLauncher.exe.
* Odinstalowanie pozostawia dane użytkownika. Nie używaj folderu istniejącej instancji do testów.

## Budowanie

W świeżej kopii gałęzi wykonaj kroki z .github/workflows/venbu-blood.yml.
Blood 0.0.21, Windows x64, Clang, MSVC, Rust, JDK 21, Python 3 i NSIS.
Użyj osobnego checkoutu, ponieważ prepare.py modyfikuje źródła w miejscu.
Test integracji: VenbuBloodLauncher.exe --blood-test (kod 0 oznacza poprawny wynik).
Testy bez logowania nie obejmują Microsoft OAuth ani wejścia do gry.

## Test samego planera

    blood check
    blood test --engine vm
    blood build --dev -o VenbuBlood.exe
    .\VenbuBlood.exe 32 24 120 8 1 21 1 0 0 28

Kolejne argumenty to RAM całkowity i dostępny w GiB, liczba modów, limit GiB,
Smart RAM (0/1), wersja Java, ZGC (0/1), liczba innych sesji, suma ich
zarezerwowanej pamięci w GiB i liczba logicznych CPU.
