# Venbu 3.0 — tester guide / instrukcja testera

**Candidate builds are not stable releases.** Use a separate Windows test account or VM and a copy of the game instance. Do not overwrite your working installation or share authentication material. Keep a backup of worlds, mods and settings.

## PL — kolejność testowania

1. Pobierz pakiet z udanego przebiegu CI dla konkretnego commitu. Zapisz identyfikator przebiegu, SHA commitu i sumę SHA-256. Porównaj pliki z release-manifest.json. Instalator jest niepodpisany; nie wyłączaj zabezpieczeń systemowych.
2. Uruchom launcher w testowym środowisku. Przejdź wszystkie zakładki przy 1280×720 i 2560×1440, ze skalą Windows 100%, 125% i 150%. Sprawdź długie nazwy, zmianę języka, motyw i ograniczenie animacji.
3. Zaloguj się na własne legalne konto Microsoft z Minecraft Java Edition; sprawdź anulowanie logowania, ponowne logowanie i wygaśnięcie sesji. Nie zapisuj kodów i tokenów w raporcie.
4. Uruchom czystą instancję Fabric 1.21.4, a następnie kopię importowanej instancji z modami. Zweryfikuj tytuł okna i zgodność modów; sprawdź, czy oryginalny folder pozostał niezmieniony.
5. Katalog Modrinth: wyszukaj znany kompatybilny projekt, sprawdź miniatury, brak wyników, przerwane połączenie, zmianę instancji podczas wyszukiwania. Zainstaluj tylko zwykły mod z zaufanego źródła i wymaganymi zależnościami; sprawdź ponowne kliknięcie instalacji, duplikaty oraz listę modów.
6. Smart Repair: użyj kopii testowej z celowo niezgodnym zwykłym modem. Podgląd nie może zmienić plików. Zmień plik po podglądzie, sprawdź odrzucenie planu. Powtórz z aktualnym planem, sprawdź kopię i odwracalne wyłączenie. Nie usuwaj światów.
7. Wydajność: zmierz trzy sesje po minimum 120 s dla każdej konfiguracji, po minimum 120 s rozgrzewki. Ta sama mapa/trasa, ustawienia, wersja gry, Java i zestaw modów. Naprzemienne warunki A/B; wyniki i regresje zachowaj w CSV. Zobacz FINAL-ACCEPTANCE-3.0.md.
8. Aktualizacja i odzyskiwanie: na kopii testowej sprawdź instalację, odinstalowanie, skróty i przywracanie danych. Weryfikuj sumy plików.

## EN — test sequence

Use an isolated Windows test environment with copied game data. Record the exact CI run, source commit and SHA-256 hashes. Check all pages, DPI scales, languages, themes and reduced motion. Verify legitimate Microsoft sign-in, cancellation and re-login. Launch clean Fabric and a copied imported instance. Search and install a compatible ordinary Modrinth project, including dependencies, and test stale results and failed requests. Verify that Smart Repair previews are read-only, rejects changed targets and creates a backup before reversible changes. Run controlled A/B performance sessions following the acceptance protocol. Test installer, update, rollback and data preservation independently.

## Report template

- Candidate version / commit / CI run:
- Windows version and DPI, resolution:
- Minecraft version, loader:
- Test step:
- Expected behavior:
- Actual behavior:
- Reproducible (yes/no):
- Sanitized screenshot or diagnostic classification:
- Result: PASS / FAIL / NOT TESTED

Never attach account tokens, session files, sign-in codes, full personal paths, private server addresses or raw account data. A failed or untested gate is not a pass. Submit technical feedback through GitHub Issues.
