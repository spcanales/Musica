# Musica para iPhone · by sp001

Edición de desarrollo para iPhone con iOS 17 o posterior. Interfaz SwiftUI y reproducción nativa con AVFoundation. El detector de BPM, los tiempos del fundido, los filtros y los perfiles usan el motor Rust de Musica.

[Descargar el proyecto para Xcode](https://github.com/spcanales/Musica/releases/latest/download/Musica-iOS-Xcode.zip) · [SHA-256](https://github.com/spcanales/Musica/releases/latest/download/Musica-iOS-Xcode.zip.sha256)

<p align="center">
  <img src="../assets/ios-home.png" width="23%" alt="Inicio y búsqueda en el iPhone">
  <img src="../assets/ios-native.png" width="23%" alt="Cola de pistas de prueba con detección de BPM">
  <img src="../assets/ios-dj.png" width="23%" alt="Tiempo por canción y fundido del DJ">
  <img src="../assets/ios-eq.png" width="23%" alt="Ecualizador con siete bandas y ocho perfiles">
</p>

## Instalar con tu equipo personal

1. Abre `ios/Musica.xcodeproj` en Xcode en un Mac con Apple Silicon. Si usas el ZIP del proyecto, descomprímelo completo y conserva la estructura de carpetas.
2. Conecta y desbloquea el iPhone. Acepta la conexión y activa el modo de desarrollador si el sistema lo solicita.
3. Selecciona el target **Musica → Signing & Capabilities**. Activa **Automatically manage signing** y selecciona tu **Personal Team**. Puedes añadir tu cuenta en **Xcode → Settings → Apple Accounts**. Si el identificador ya está reservado, elige uno propio y mantenlo en futuras instalaciones.
4. Selecciona tu iPhone como destino y pulsa **⌘R**. Instala las nuevas compilaciones con el mismo equipo e identificador para conservar los datos de la app.

El proyecto no contiene certificados ni perfiles. Para instalar en el teléfono usa el proyecto de Xcode y tu propia firma. [Guía de Apple para ejecutar una app en un dispositivo](https://developer.apple.com/documentation/xcode/running-your-app-in-simulator-or-on-a-device).

## Escuchar y mezclar

- Usa la carpeta para importar audio desde Archivos. Musica copia los archivos en su biblioteca. Al quitar una pista de la cola elimina esa copia, conservando el original.
- Pega un enlace HTTPS de audio, HLS o una pista de YouTube o SoundCloud y pulsa la flecha. Los enlaces quedan guardados localmente. Evita URLs con credenciales.
- Para buscar, elige el proveedor, escribe el término y pulsa la flecha. Abre una pista individual y pulsa **Añadir**. Si el proveedor pide consentimiento o no ofrece la pista en la web móvil, puedes pegar su enlace directamente. Pulsa la pista de la cola para reproducirla.
- **DJ** usa dos reproductores para el audio nativo. Ajusta la duración por canción entre 10 segundos y 5 minutos y el fundido entre 1 y 12 segundos, con un máximo de la mitad de la duración. El análisis automático lee hasta 18 segundos por archivo local. Puedes indicar el BPM desde **…**. Sin un tempo disponible, sigue la cola. Desactivar DJ cancela la mezcla y recupera el orden.
- **Ecualizador** ajusta siete bandas entre −12 y +12 dB, con ocho perfiles y restablecimiento. Cambia durante la reproducción de archivos y audio progresivo compatible. HLS queda sin ecualizar.
- El audio nativo admite segundo plano y controles multimedia. Los reproductores web de [YouTube](https://developers.google.com/youtube/iframe_api_reference) y [SoundCloud](https://developers.soundcloud.com/docs/api/html5-widget) necesitan conexión y se pausan en segundo plano. El DJ y el ecualizador no procesan su audio. La disponibilidad depende de cada pista y proveedor.
- Toca el icono para leer los créditos y la licencia. Esta primera versión para iPhone no incluye descargas, recomendaciones, sincronización ni un instalador de actualizaciones desde GitHub.

## Compilar y probar

El ZIP de GitHub Releases incluye las dos bibliotecas ARM64 en `ios/Prebuilt`. El script de Xcode verifica las sumas de los binarios y del código Rust. Si se modifica el motor, o al compilar desde el repositorio sin estas bibliotecas, prepara Rust con `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`. El proyecto no necesita CocoaPods.

Desde la raíz del proyecto en un Mac con Xcode y Rust, estas pruebas ejecutan pulsos sintéticos en una biblioteca aislada. La opción `--online` también comprueba dos grabaciones públicas de voz de la NASA en los reproductores web.

```sh
xcrun simctl list devices available
SIMULATOR_UDID="<UDID del simulador>" ios/test.sh --online
```

Basado en [Senthym](https://github.com/fabox-os/Senthym) de fabox-os. [GNU GPL-3.0](../LICENSE).
