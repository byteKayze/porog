<div align="center">
  <img src="docs/porog.svg" width="100%" alt="ПОРОГ — APK preflight">
  <h1>ПОРОГ / POROG</h1>
  <p>Проверь APK перед обновлением. Локально, с доказательствами, без установки.</p>
  <p><a href="README.en.md">English</a> · <a href="demo/example.md">Пример отчёта</a> · <a href="docs/QA.md">Проверки</a></p>
</div>

## Скачать 0.1.0

[Windows x64 EXE](https://github.com/byteKayze/porog/releases/download/v0.1.0/porog-windows-x64.exe) · [Linux x64](https://github.com/byteKayze/porog/releases/download/v0.1.0/porog-linux-x64) · [ZIP и SHA-256](https://github.com/byteKayze/porog/releases/tag/v0.1.0). SDK и Java устанавливаются отдельно. В примерах ниже бинарник называется apkfit; подставьте имя скачанного файла либо переименуйте его.

## Для кого

Для тех, кто сравнивает версии Android-приложений, переносит их между магазинами, проверяет новый APK перед установкой и делает технические обзоры. RuStore в документации описывает [отсутствие предварительной проверки совместимости](https://www.rustore.ru/help/users/start/installation-and-update-errors) и [проблемы несовпадающей подписи](https://www.rustore.ru/help/guides/check-sign); ПОРОГ делает **локальное сравнение доказательств**, а не обещает предсказать установку.

| Проверка | Источник | Интерпретация |
|---|---|---|
| SHA-256 APK | RustCrypto sha2 | Хэш конкретного файла до/после запуска инструментов |
| minSdk, targetSdk, versionCode, package | AAPT2 badging | Заявленные поля, не результат установки |
| ABI, разрешения, features | AAPT2 badging | Имена объявленных/выведенных сведений; нет теста hardware |
| Подписанты | apksigner verify --print-certs | Реальная проверка подписи + SHA-256 сертификатов |
| Изменение package / API ниже minSdk | Профиль + сравнение | Конкретное несоответствие |
| Разные подписанты, ABI, split | Сравнение | REVIEW, анализ lineage/rotation вручную |

**Не антивирус, не установщик, не средство обхода подписи.** Не подключается к Android, не скачивает APK, не меняет входные файлы или настройки. Никаких обещаний безопасности, доверия издателю или успешной установки.

## Быстрый старт

Скачайте только действующий APK, который вправе анализировать, и официальный [Android SDK Build Tools](https://developer.android.com/tools/releases/build-tools) / [SDK command-line tools](https://developer.android.com/tools/sdkmanager). Требуются AAPT2 и apksigner (Java runtime для apksigner). Явно указывайте пути. Исполняемый файл ПОРОГ называется `apkfit`.

```bash
./apkfit demo
./apkfit inspect ./app.apk --aapt2 /path/to/aapt2 --apksigner /path/to/apksigner \
    --api 33 --abi arm64-v8a,armeabi-v7a
./apkfit compare ./old.apk ./new.apk --aapt2 /path/to/aapt2 --apksigner /path/to/apksigner \
    --api 35 --abi arm64-v8a,armeabi-v7a --strict --out report.md
```

Windows PowerShell (не .bat через shell, а официальный Java JAR):

```powershell
.\apkfit.exe compare .\old.apk .\new.apk --aapt2 "C:\Android\build-tools\36.0.0\aapt2.exe" --apksigner-jar "C:\Android\build-tools\36.0.0\lib\apksigner.jar" --java "C:\Java\bin\java.exe" --api 35 --abi arm64-v8a --out report.md
```

Укажите реальный полный список ABI устройства в профиле. Узнать его можно из характеристик производителя или из собственного уже имеющегося отчёта. ПОРОГ сам не опрашивает телефон. `--lang en` включает английский, по умолчанию русский. Markdown создаётся только новым файлом `.md`, существующее имя не перезаписывается.

### Коды завершения

- 0: отчёт сформирован. При `--strict` — в проверяемых полях нет известных блоков или REVIEW. **Не гарантия установки.**
- 2: ошибочный ввод, файл, изменение APK при чтении, ошибка вывода.
- 3: `--strict`, API ниже minSdk либо при compare другой package ID.
- 4: `--strict`, есть предупреждение или недостаточное доказательство, включая отсутствующую ABI-декларацию, разные подписанты, features, неполный профиль, preview SDK, неподтверждённую подпись.
- Без `--strict` отчёт при BLOCK/REVIEW также возвращает 0; для CI явно используйте `--strict`.

### Почему различная подпись — REVIEW

Даже успешно проверенные подписи разных файлов не доказывают, что APK подписан доверенным издателем. Android поддерживает [ротацию ключей](https://developer.android.com/tools/apksigner), поэтому совпадение/различие SHA-256 — доказательство о наборах сертификатов, не готовый вывод об update lineage. Не удаляйте старое приложение только потому, что новая подпись отличается: удаление может потерять данные.

### Модель угроз и ограничения

- Лимит APK 4 GiB; SHA-256 до/после, метаданные проверяются. Это обнаруживает ordinary/стойкую подмену содержимого между снимками, **но не атомарный snapshot** и не защищает от hostile A→B→A подмены в момент запуска. Храните APK на неподвижном локальном диске и используйте доверенное SDK; если файл меняется или недоверенная программа может его менять, не рассчитывайте на отчёт.
- SDK запускается напрямую с фиксированными argv; строки путей не подставляются в shell. Windows — только собственно EXE либо java.exe с apksigner.jar. Для Java и JAR в Windows нужны обычные однозначные локальные пути короче 260 UTF-16 единиц; каноническая идентичность проверяется, неподдерживаемые пути отклоняются. Доверяйте установленным SDK-инструментам; сама ОС исполняет эти программы с вашими правами.
- На команду 15 с по умолчанию, 100–120000 мс настраиваемо; stdout 256 KiB, stderr 64 KiB; содержимое stderr не раскрывается. При превышении/ошибке — UNKNOWN/REVIEW. Встроенный таймер ограничивает ожидание прямого процесса/pipe, но не гарантирует завершение дочерних процессов внешних SDK-скриптов.
- AAPT2 badging не является исчерпывающим AndroidManifest-анализом. Требуемые features и поддержка всех split APK/XAPK/APKS, device policy / targetSdk install thresholds / downgrade / ABI translation / runtime, hardware не проверяются; permission diff — **по именам**, не maxSdk/flags/grants. Скрытые или неполные данные не превращаются в PASS.
- Отчёт не включает локальные пути, raw tool logs или certificate DN. Он содержит package ID, имена permissions/features, SHA-256 APK и подписантов: перед публикацией проверьте, что этими метаданными можно поделиться.

## Сборка

Rust 1.85+; SHA-256 — закреплённый RustCrypto `sha2 = 0.10.9`, lockfile содержит контрольные суммы зависимостей.

```bash
cargo fetch --locked
cargo build --release --locked --offline
cargo test --locked --offline
python3 tests/cli_test.py target/release/apkfit
python3 tests/real_sdk_test.py target/release/apkfit /sdk/build-tools/36.0.0/aapt2 /sdk/build-tools/36.0.0/apksigner
```

Тестовые APK — собственные минимальные синтетические манифесты с тестовыми сертификатами; ключи не входят в репозиторий. Они не предназначены для установки. SDK/Java не упакованы. [Нативный CI 52522908633](https://github.com/byteKayze/porog/actions/runs/52522908633) прошёл: Linux/macOS 23 Rust-теста, Windows 26; Linux 34/34 CLI и 10/10 реальных SDK-проверок, Windows 10/10 официальных AAPT2 и Java/JAR. Реальные синтетические подписи, без телефона. Скачанный Linux-бинарник дополнительно прошёл 34/34; публичные SHA-256 совпали.

Источники: [AAPT2](https://developer.android.com/tools/aapt2), [apksigner](https://developer.android.com/tools/apksigner), [Android app manifest](https://developer.android.com/guide/topics/manifest/manifest-intro).

Лицензия MIT; notices зависимостей в `licenses/`.
