# Venbu Blood 0.1.0

Eksperymentalny moduł konsolowy na bazie src/performance.rs z Venbu v3.4.0.
Wylicza rozmiar sterty, flagi GC i maksymalną liczbę równoległych zadań.
Nie czyta profili ani tokenów, nie zapisuje konfiguracji i nie aktualizuje Venbu.
Oryginalny launcher w sąsiednim katalogu pozostaje wersją Rust.
GUI, konta, pobieranie plików, start gry, GRAJ+, instalator i aktualizacje nie zostały jeszcze przeniesione.

## Uruchomienie

Z Blood 0.0.21 i Clang 16+ w katalogu venbu_blood:

    blood check
    blood test --engine vm
    blood build --dev -o VenbuBlood.exe
    .\VenbuBlood.exe 32 24 120 8 1 21 1 0 0 28

Kolejno podaj RAM całkowity i dostępny w GiB, liczbę modów, limit GiB,
Smart RAM (0/1), wersję Java, ZGC (0/1), liczbę innych sesji, sumę ich
zarezerwowanej pamięci w GiB i liczbę logicznych CPU. Dane wpisujesz ręcznie.
Pierwsza linia wyniku to limit pracowników przy co najmniej 12 zadaniach.
Druga zawiera opcje JVM. Kod wyjścia 2 oznacza nieprawidłowe dane.
Jak w 3.4.0 minimalna sterta to 2 GiB nawet przy niższej dostępnej pamięci.
