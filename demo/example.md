**СИНТЕТИЧЕСКОЕ ДЕМО**

# POROG · 0.1.0
Локальная проверка APK. Не установщик и не антивирус.
  API: 33
  ABI: arm64-v8a

## Старый APK
  Пакет: example.demo
  APK SHA-256: неизвестно
  versionCode: 1
  minSdk: 23
  targetSdk: 36
  ABI: arm64-v8a
  Features (объявлены/выведены): 0
  Разрешения (объявления): 1
  Подпись: подтверждена apksigner
  SHA-256: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  • android.permission.INTERNET

## Новый APK
  Пакет: example.demo
  APK SHA-256: неизвестно
  versionCode: 2
  minSdk: 35
  targetSdk: 36
  ABI: arm64-v8a
  Features (объявлены/выведены): 0
  Разрешения (объявления): 2
  Подпись: подтверждена apksigner
  SHA-256: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  • android.permission.CAMERA
  • android.permission.INTERNET

## Изменения разрешений
  + android.permission.CAMERA
  Учитываются имена, не maxSdk/flags/эффективные grants.

## Проверки / доказательства
  [ФАКТ] apksigner завершился успешно; SHA-256 подписантов получены.
  [БЛОК] API устройства ниже minSdk APK.
  [ФАКТ] Есть пересечение объявленных ABI с профилем.
  [ФАКТ] Установка, required features, правила магазина/OS и работа приложения не тестировались.
  [ФАКТ] ID пакета совпадает.
  [ФАКТ] versionCode выше.
  [ФАКТ] Наборы SHA-256 подтверждённых подписантов совпадают.

БЛОК: есть конкретное несоответствие.
