# Musica para iPhone · by sp001

Edición de desarrollo para iPhone con iOS 17 o posterior. Interfaz SwiftUI y reproducción nativa con AVFoundation. El detector de BPM, los tiempos del fundido, los filtros y los perfiles usan el motor Rust de Musica.

[Descargar el proyecto para Xcode](https://github.com/spcanales/Musica/releases/latest/download/Musica-iOS-Xcode.zip) · [SHA-256](https://github.com/spcanales/Musica/releases/latest/download/Musica-iOS-Xcode.zip.sha256)

<p align="center">
  <img src="../assets/ios-autocomplete.png" width="23%" alt="Inicio y búsqueda en el iPhone">
  <img src="../assets/ios-offline.png" width="23%" alt="Copias locales y descargas disponibles">
  <img src="../assets/ios-discovery.png" width="23%" alt="Escucha previa de sugerencias">
  <img src="../assets/ios-eq.png" width="23%" alt="Ecualizador con siete bandas y ocho perfiles">
</p>

## Instalar con tu equipo personal

1. Abre `ios/Musica.xcodeproj` en Xcode en un Mac con Apple Silicon. Si usas el ZIP del proyecto, descomprímelo completo y conserva la estructura de carpetas.
2. Conecta y desbloquea el iPhone. Acepta la conexión y activa el modo de desarrollador si el sistema lo solicita.
3. Selecciona el target **Musica → Signing & Capabilities**. Activa **Automatically manage signing** y selecciona tu **Personal Team**. Puedes añadir tu cuenta en **Xcode → Settings → Apple Accounts**. Si el identificador ya está reservado, elige uno propio y mantenlo en futuras instalaciones.
4. Selecciona tu iPhone como destino y pulsa **⌘R**. Instala las nuevas compilaciones con el mismo equipo e identificador para conservar los datos de la app.

El proyecto no contiene certificados ni perfiles. Para instalar en el teléfono usa el proyecto de Xcode y tu propia firma. [Guía de Apple para ejecutar una app en un dispositivo](https://developer.apple.com/documentation/xcode/running-your-app-in-simulator-or-on-a-device).

## Escuchar y mezclar

- Usa la carpeta para importar audio desde Archivos. Musica copia los archivos en su biblioteca. La copia local se elimina cuando la pista ya no está en la cola ni en ninguna lista. El original se conserva.
- Pega un enlace HTTPS de audio, HLS o una pista de YouTube o SoundCloud y pulsa la flecha. Los enlaces quedan guardados localmente. Evita URLs con credenciales.
- Elige **YouTube Music** o **SoundCloud**. Desde el segundo carácter, Musica consulta el servicio seleccionado y sugiere artistas y canciones mientras escribes. Pulsa **↖** para completar el texto y seguir escribiendo, o **Buscar** para ver todos los resultados.
- Toca un artista para buscar sus canciones en YouTube Music o ver las pistas de su perfil en SoundCloud. Toca un título para reproducirlo o **+** para añadirlo a la cola sin cambiar de pista. Una marca indica que ya está en la cola. Si no aparece la canción, puedes pegar su enlace directo.
- Pulsa **Tu cola** o la carátula del minirreproductor para volver a los controles completos. **Resultados** recupera la última búsqueda. Cambiar de servicio o borrar el texto mantiene la reproducción dentro de Musica.
- Usa **⌄** para contraer el reproductor. Musica recuerda tu elección al cambiar de pista y al volver a abrir la app. Toca la carátula del minirreproductor para expandirlo.
- El corazón guarda la pista en **Tus me gusta**. También puedes mantener pulsado un resultado o abrir el menú **…** de una pista. Encontrarás los favoritos al principio de **Listas**.
- **Aleatorio** conserva la pista actual y cambia el orden de reproducción sin reordenar tus listas. **Repetir** alterna entre lista, canción y desactivado. El botón siguiente permite saltar una canción aunque esté en repetición. DJ tiene prioridad sobre ambos controles.
- Abre **Listas** con el icono de notas musicales de la barra superior. Crea una lista vacía o usa **Guardar tu cola como lista**. Para guardar un resultado, pulsa el botón de lista con un signo **+** junto a la canción. En la cola también puedes usar **… → Añadir a lista**. El botón **⊕** añade la canción a la cola habitual.
- En una lista puedes reproducir desde el principio o tocar una pista para empezar ahí. Usa **Editar** para reordenar, desliza una pista para quitarla y usa **…** para cambiar el nombre o eliminar la lista. La cola habitual se conserva y las listas se guardan en el iPhone.
- En **Listas → tu lista → Sugerencias** toca la carátula o el título para escuchar y pausar una canción sin modificar la cola ni la lista. **+** la añade sin cortar el audio. **×** o volver atrás recupera la pista anterior en su posición, incluso si estaba pausada. Desliza para descartar una sugerencia o pulsa **Más**. La sección también aparece al final de una lista que tenga entre 1 y 499 pistas.
- Musica calcula afinidades de artistas en el iPhone con ALS para feedback implícito. Compara la lista con las demás listas y la cola. Para buscar candidatos en línea, consulta hasta tres pistas públicas por tanda mediante identificadores, perfiles y nombres de artistas o títulos. Los archivos locales se comparan en el dispositivo. La lista completa se queda en el teléfono.
- Al cambiar de vídeo, Musica reutiliza el reproductor visible de YouTube cuando está disponible. Para SoundCloud prepara un solo reproductor en pausa para la siguiente canción de la cola o lista. El tiempo de inicio depende de la red y del servicio.
- **DJ** usa dos reproductores para el audio nativo. Ajusta la duración por canción entre 10 segundos y 5 minutos y el fundido entre 1 y 12 segundos, con un máximo de la mitad de la duración. El análisis automático lee hasta 18 segundos por archivo local. Puedes indicar el BPM desde **…**. Sin un tempo disponible, sigue la cola. Desactivar DJ cancela la mezcla y recupera el orden.
- **Ecualizador** ajusta siete bandas entre −12 y +12 dB, con ocho perfiles y restablecimiento. Cambia durante la reproducción de archivos y audio progresivo compatible. HLS queda sin ecualizar.
- El audio nativo admite segundo plano y controles multimedia. Para [SoundCloud](https://developers.soundcloud.com/docs/api/html5-widget), Musica activa la sesión de audio y mantiene el reproductor al cambiar de app o bloquear el iPhone. La continuidad depende de iOS, del reproductor y de la conexión. Si fuerzas el cierre de Musica, se detiene.
- [YouTube exige que su reproductor integrado esté visible](https://developers.google.com/youtube/terms/developer-policies-guide). En la edición que usa ese reproductor, la pista queda en pausa al pasar a segundo plano. Para escuchar con la pantalla bloqueada, pulsa **↗** junto al título o **… → Abrir en YouTube Music**. El enlace incluye la posición actual si la hay. La reproducción fuera de Musica depende de la app de destino y de [YouTube Music Premium](https://support.google.com/youtubemusic/answer/6313552?hl=es). La cola de Musica no se transfiere.
- El DJ y el ecualizador no procesan el audio de los reproductores integrados de YouTube y SoundCloud.
- Toca el icono para leer los créditos y la licencia. Esta primera versión para iPhone no incluye sincronización ni un instalador de actualizaciones desde GitHub.

## Descargas

Pulsa la flecha en la cola o en una lista para descargar un archivo HTTPS de audio que tengas derecho a guardar. El límite por pista es 250 MB. Mantén Musica abierta hasta que veas la marca de verificación. Toca el progreso para cancelar.

En YouTube Music, SoundCloud y HLS, toca el icono de enlace para asociar una copia autorizada mediante un enlace directo a un archivo. Musica no convierte transmisiones en descargas. Las direcciones del reproductor se mantienen separadas del almacenamiento local.

En **Listas → Descargas** puedes reproducir la copia incluso si ya quitaste la canción de la cola. La marca de verificación permite borrar la copia sin alterar la referencia original. Para escuchar el cambio, vuelve a iniciar la pista.

## Compilar y probar

### Edición nativa de desarrollo para iPhone

Desde la raíz del repositorio, ejecuta `bash ios/Probe/prepare.sh` y abre `target/ios-native.noindex/project/ios/Musica.xcodeproj`. Selecciona un iPhone físico, tu equipo personal y la configuración Debug. La preparación verifica el SHA-256 del paquete de [Python para iOS de BeeWare](https://github.com/beeware/Python-Apple-support/releases/tag/3.14-b16) y utiliza las dependencias de `macos/runtime`. El proyecto normal y el ZIP de distribución conservan la reproducción web.

La edición nativa solicita a yt-dlp una dirección temporal para cada pista compatible de YouTube Music y SoundCloud. AVPlayer reproduce el audio sin abrir el reproductor web. El motor Rust procesa las muestras cuando están disponibles. El ecualizador no se aplica a HLS. La cola, la búsqueda, los enlaces y las listas usan la misma ruta. Musica prepara la siguiente pista y conserva solo la referencia original en la biblioteca.

Usa esta edición con contenido autorizado. La integración es experimental y ajena a la API oficial. Admite audio público o no listado sin DRM ni inicio de sesión. Para SoundCloud usa enlaces completos de pista con audio AAC en HLS o MP3 directo. Si la pista no es compatible, Musica intenta el reproductor web en primer plano. En ese caso pueden aparecer avisos del servicio y la reproducción en segundo plano puede quedar en pausa. La disponibilidad depende del servicio.

**Acerca de Musica → Probar con Apollo 11** reproduce un fragmento de voz de hasta 25 segundos. Para comprobar el cambio de pista en un iPhone físico, inicia desde Xcode con la variable de entorno `MUSICA_VOICE_QA=1`. Bloquea el teléfono durante 15 segundos cuando empiece la primera voz. El ensayo usa una biblioteca temporal y registra el avance de dos grabaciones de la NASA. Quita la variable y vuelve a abrir la app para recuperar tu biblioteca habitual.

Para probar la escucha previa con una grabación de voz de la NASA en SoundCloud, usa las dos variables `MUSICA_VOICE_QA=1` y `MUSICA_PREVIEW_QA=1`. El ensayo comprueba la reproducción nativa, la pausa y la incorporación a una lista temporal sin alterar la cola. Desactiva ambas variables tras la prueba.

### Proyecto de distribución

El ZIP de GitHub Releases incluye las dos bibliotecas ARM64 en `ios/Prebuilt`. El script de Xcode verifica las sumas de los binarios y del código Rust. Si se modifica el motor, o al compilar desde el repositorio sin estas bibliotecas, prepara Rust con `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`. El proyecto no necesita CocoaPods.

Desde la raíz del proyecto en un Mac con Xcode y Rust, estas pruebas ejecutan pulsos sintéticos en una biblioteca aislada. La opción `--online` también comprueba el autocompletado, las sugerencias de playlist, la búsqueda por artista y dos grabaciones públicas de voz de la NASA al cambiar de app en el simulador. La prueba en segundo plano de SoundCloud reproduce unos segundos de voz con el volumen del reproductor al 4 %.

```sh
xcrun simctl list devices available
SIMULATOR_UDID="<UDID del simulador>" ios/test.sh --online
```

Basado en [Senthym](https://github.com/fabox-os/Senthym) de fabox-os. [GNU GPL-3.0](../LICENSE).
