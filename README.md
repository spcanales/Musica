<div align="center">
  <img src="assets/icon-256.png" alt="Icono de Musica" width="116">
  <h1>Musica para macOS, Debian, Android e iOS</h1>
  <p>Tu biblioteca local, YouTube Music y SoundCloud con modo DJ y ecualizador en tiempo real.</p>
  <p>
    <a href="https://github.com/spcanales/Musica/releases/latest/download/Musica-arm64.zip"><img src="assets/descargar-mac.svg" width="264" alt="Descargar Musica para Mac con Apple Silicon"></a>
    <a href="https://github.com/spcanales/Musica/releases/latest/download/Musica-linux-amd64.deb"><img src="assets/descargar-amd64.svg" width="264" alt="Descargar para Debian · Intel / AMD (.deb)"></a>
    <a href="https://github.com/spcanales/Musica/releases/latest/download/Musica-linux-arm64.deb"><img src="assets/descargar-arm64.svg" width="264" alt="Descargar para Debian · ARM64 (.deb)"></a>
    <a href="https://github.com/spcanales/Musica/releases/latest/download/Musica-android-arm64.apk"><img src="assets/descargar-android.svg" width="264" alt="Descargar Musica para Android ARM64 (APK)"></a>
    <a href="https://github.com/spcanales/Musica/releases/latest/download/Musica-iOS-Xcode.zip"><img src="assets/descargar-ios.svg" width="264" alt="Descargar el proyecto de Musica para iPhone con Xcode"></a>
  </p>
  <p><a href="https://github.com/spcanales/Musica/releases/latest">Última versión y sumas SHA-256</a> · <a href="#macos">Mac con Apple Silicon</a> · <a href="packaging/debian/README.md">Guía para Debian</a> · <a href="android/README.md">Guía para Android</a> · <a href="#musica-para-iphone">Instalar en iPhone</a></p>
</div>

## Musica para iPhone

[Descarga el proyecto para Xcode](https://github.com/spcanales/Musica/releases/latest/download/Musica-iOS-Xcode.zip) · [Verificar SHA-256](https://github.com/spcanales/Musica/releases/latest/download/Musica-iOS-Xcode.zip.sha256) · [Guía de iOS](ios/README.md)

Necesitas un **iPhone con iOS 17 o posterior**, un Mac con Apple Silicon, Xcode y una cuenta de Apple. El ZIP incluye el motor Rust compilado para iPhone y simulador. La app se firma con tu cuenta al instalarla desde Xcode.

<p align="center">
  <a href="assets/ios-autocomplete.png"><img src="assets/ios-autocomplete.png" width="23%" alt="Búsqueda de artistas y canciones mientras escribes"></a>
  <a href="assets/ios-discovery.png"><img src="assets/ios-discovery.png" width="23%" alt="Sugerencias de una playlist con botones para escuchar y añadir"></a>
  <a href="assets/ios-offline.png"><img src="assets/ios-offline.png" width="23%" alt="Cola con descargas guardadas y pendientes en iOS"></a>
  <a href="assets/ios-eq.png"><img src="assets/ios-eq.png" width="23%" alt="Ecualizador de siete bandas"></a>
</p>

*Capturas del simulador de iPhone. Las pistas de demostración usan pulsos de prueba.*

### Novedades móviles

- **Buscar** sugiere artistas y canciones mientras escribes. Cambia de catálogo o vuelve a la cola mientras escuchas.
- **Listas** permite crear, guardar la cola, renombrar, reordenar y marcar favoritas con el corazón. Cada lista conserva su orden aunque actives el modo aleatorio.
- **Sugerencias** combina artistas de tus listas y resultados del catálogo mediante ALS para feedback implícito. Toca una canción para escucharla sin agregarla. **+** la guarda y **×** recupera la reproducción anterior.
- **Descargas** guarda audio autorizado de enlaces HTTPS directos. Usa la flecha para descargar, el indicador de progreso para cancelar y la marca de verificación para eliminar la copia local. En pistas de YouTube Music y SoundCloud, el icono de enlace permite asociar un archivo autorizado que tú proporciones. Los enlaces de streaming de ambos catálogos quedan excluidos de las descargas.
- **Reproductor compacto**, aleatorio, repetición de una canción o de toda la lista y precarga de la pista siguiente.

### Instalar en el iPhone

1. Descarga **Musica-iOS-Xcode.zip**, descomprímelo completo y abre `ios/Musica.xcodeproj`. Mantén las carpetas juntas.
2. Conecta y desbloquea tu iPhone. Acepta **Confiar** y activa el modo de desarrollador si el dispositivo lo solicita.
3. En Xcode selecciona el proyecto y el destino **Musica → Signing & Capabilities**. Activa **Automatically manage signing** y elige tu **Personal Team**. Si falta tu cuenta, añádela en **Xcode → Settings → Apple Accounts**. Si el identificador ya está ocupado, usa uno propio.
4. Selecciona tu iPhone como destino y pulsa **⌘R**. Para actualizar, instala el nuevo proyecto con el mismo equipo e identificador.

El modo DJ mezcla archivos locales, descargas y enlaces de audio nativo compatibles. El ecualizador procesa audio PCM compatible. El proyecto estándar incluye los reproductores web de los catálogos. YouTube se pausa al salir de Musica. La continuidad de SoundCloud depende de iOS y del servicio.

El ZIP también incluye los archivos para preparar la [edición nativa experimental de iPhone](ios/README.md#edición-nativa-de-desarrollo-para-iphone). Usa AVPlayer para pistas compatibles de YouTube Music y SoundCloud y permite escuchar con la pantalla bloqueada. Requiere preparar el proyecto en el Mac y firmarlo para el dispositivo.

La edición de iOS se añadió a la [release 1.5.5](https://github.com/spcanales/Musica/releases/tag/v1.5.5) después de crear el tag. En esa release elige **Musica-iOS-Xcode.zip**. El archivo **Source code** generado por GitHub corresponde al tag original.

### Android · APK actualizado de la 1.5.5

El [APK actualizado de Musica 1.5.5](https://github.com/spcanales/Musica/releases/download/v1.5.5/Musica-android-arm64.apk) incluye las mejoras móviles anteriores. Si ya tienes la primera compilación 1.5.5, instala este APK sobre ella sin desinstalar Musica. El actualizador solo avisa de versiones superiores. [Guía de Android](android/README.md).

<p align="center">
  <a href="assets/android-search.png"><img src="assets/android-search.png" width="31%" alt="Búsqueda con autocompletado en Android"></a>
  <a href="assets/android-playlist.png"><img src="assets/android-playlist.png" width="31%" alt="Lista con escucha previa y recomendaciones en Android"></a>
  <a href="assets/android-offline.png"><img src="assets/android-offline.png" width="31%" alt="Estado de descarga, favoritos y controles de reproducción en Android"></a>
</p>

## Musica 1.5.5 · Actualizaciones en Android

La [versión 1.5.5](https://github.com/spcanales/Musica/releases/tag/v1.5.5) incorpora el actualizador de Android. Musica busca una versión estable en GitHub al iniciar y descarga el APK cuando pulsas **Actualizar**. Elige **Luego** para seguir escuchando.

**Si usas Musica 1.5.4 en Android**, [instala el APK de la 1.5.5](https://github.com/spcanales/Musica/releases/download/v1.5.5/Musica-android-arm64.apk) sobre la app actual una vez, sin desinstalarla. A partir de la 1.5.5 podrás actualizar desde Musica.

1. Toca el icono o el nombre de **Musica** para abrir **Acerca de Musica**. Desde ahí puedes pulsar **Buscar actualizaciones** o desactivar **Buscar al iniciar**.
2. Pulsa **Actualizar**. Musica comprueba el tamaño, la suma SHA-256, la versión, el identificador del paquete, la arquitectura ARM64 y la firma del APK.
3. Si Android solicita autorización, pulsa **Abrir ajustes de instalación**, permite la instalación desde Musica y vuelve a la app. Confirma la actualización y pulsa **Abrir**. La reproducción se interrumpe durante la instalación y se conservan la cola, la posición y los ajustes del DJ y del ecualizador.

<p align="center">
  <a href="assets/android-actualizacion.png"><img src="assets/android-actualizacion.png" width="31%" alt="Musica muestra una actualización disponible y permite elegir Actualizar o Luego"></a>
  <a href="assets/android-verificacion.png"><img src="assets/android-verificacion.png" width="31%" alt="APK verificado y acceso al permiso de instalación de Android"></a>
  <a href="assets/android-acerca.png"><img src="assets/android-acerca.png" width="31%" alt="Acerca de Musica con la versión instalada, la búsqueda al iniciar y los créditos"></a>
</p>

*Actualización de Musica 1.5.5-rc.1 a 1.5.5 en un Pixel 6a virtual con Android 16. De izquierda a derecha se muestran el aviso al iniciar, la verificación del APK y la versión instalada.*

**Acerca de Musica** también muestra **by sp001**, los créditos de Senthym de fabox-os y las bibliotecas utilizadas. Puedes abrir el código fuente y leer la licencia GNU GPL-3.0 completa sin conexión.

**En Mac y Debian**, abre **Ajustes → Acerca de Musica → Buscar actualizaciones** y pulsa **Actualizar y reiniciar**. En Debian, confirma la instalación cuando te lo pida el escritorio.

## Musica para Android

En un teléfono **ARM64 con Android 8.0 o posterior**, [descarga el último APK](https://github.com/spcanales/Musica/releases/latest/download/Musica-android-arm64.apk) y ábrelo para instalar Musica. Si probaste la alpha, la versión publicada se instala por separado.

<p align="center">
  <a href="assets/android-mezcla.png"><img src="assets/android-mezcla.png" width="31%" alt="Musica en Android mezclando dos pistas en la cola"></a>
  <a href="assets/android-dj.png"><img src="assets/android-dj.png" width="31%" alt="Modo DJ en Android con duración por canción y fundido configurables"></a>
  <a href="assets/android-ecualizador.png"><img src="assets/android-ecualizador.png" width="31%" alt="Ecualizador de siete bandas de Android con el perfil House activo"></a>
</p>

- **Streaming y archivos.** Busca en YouTube Music o SoundCloud, comparte un enlace con Musica o abre audio del teléfono. La cola sigue sonando con la pantalla bloqueada.
- **Modo DJ.** Elige cuánto escuchar de cada pista y cuánto dura el fundido. Musica busca el BPM más cercano y prepara la siguiente pista antes de bajar la actual. Desactiva DJ para recuperar el orden de la cola.
- **Ecualizador.** Pulsa los tres deslizadores junto a DJ. Elige uno de ocho perfiles o ajusta las siete bandas entre −12 y +12 dB. El cambio se aplica a las dos pistas durante la mezcla. El interruptor conserva tu ajuste para comparar el sonido. **Restablecer** devuelve las bandas a cero.

La primera edición de Android se incorporó a la [release 1.5.4](https://github.com/spcanales/Musica/releases/tag/v1.5.4) después de publicar el tag de escritorio. Consulta la [guía de Android](android/README.md) para ver el alcance, las pruebas y cómo compilar. Las secciones siguientes describen la versión de escritorio.

## Musica 1.5.4 · Reproducción y rendimiento

La [versión 1.5.4](https://github.com/spcanales/Musica/releases/tag/v1.5.4) corrige un salto prematuro al final de algunas canciones y reduce el consumo de memoria y CPU. Para instalarla desde Musica, abre **Ajustes → Acerca de Musica → Buscar actualizaciones** y pulsa **Actualizar y reiniciar**.

- **Final de cada canción.** Con DJ desactivado, un corte de conexión podía hacer que Musica saltara a la siguiente pista. Si detecta un corte, ahora reproduce el audio que queda en el búfer y solicita una nueva conexión desde el final de ese audio. Tiene en cuenta el redondeo de las duraciones.
- **Conexiones inestables.** Si fallan los dos intentos de reconexión, la canción queda seleccionada y se guarda la posición. Pulsa **Reproducir** para reintentar. La caché comprueba que cada bloque esté completo y en el lugar correcto antes de guardar el archivo.
- **Menor consumo.** Musica comparte las fuentes del sistema, dibuja solo las filas visibles de la cola y escribe las descargas por bloques. Al reproducir archivos locales evita iniciar el proceso auxiliar de streaming si no hace falta.

### Rendimiento medido en Mac con Apple Silicon

| Escenario | RAM 1.5.3 | RAM 1.5.4 | CPU 1.5.3 | CPU 1.5.4 |
|---|---:|---:|---:|---:|
| Cola de 200 pistas locales en reproducción | 459 MiB | 98 MiB | 5,53 % | 1,62 % |
| Biblioteca de 10 pistas locales en reproducción | 489 MiB | 115 MiB | 8,63 % | 2,68 % |
| Ajustes con la reproducción en pausa | 487 MiB | 111 MiB | 0,64 % | 0,24 % |

Se compararon compilaciones optimizadas de 1.5.3 y 1.5.4 de prueba en el mismo Mac, con archivos WAV sintéticos y el mismo ecualizador. Tras 4 segundos de arranque se midieron 12 segundos de actividad, incluidos los procesos auxiliares. La RAM es la mediana de la memoria residente (RSS) y la CPU es el promedio respecto de un núcleo. Los resultados pueden variar con el equipo, las carátulas y el uso de streaming.

## Musica 1.5.3 · Mejoras del actualizador

La [versión 1.5.3](https://github.com/spcanales/Musica/releases/tag/v1.5.3) está disponible para Mac con Apple Silicon y Debian AMD64 y ARM64. Si tienes la 1.5.2, abre **Ajustes → Acerca de Musica → Buscar actualizaciones** y pulsa **Actualizar y reiniciar**.

Esta versión corrige tres problemas en Debian.

- **Autorización.** Musica usa el agente de Polkit del escritorio. Si falta, te avisa y puedes reintentar sin que la app se quede esperando una contraseña en la terminal. Si cancelas, conservas la versión instalada.
- **Instalación.** APT puede leer el paquete verificado con su usuario restringido, sin cambiar los permisos de tu carpeta personal. El paquete incluye `pkexec` como dependencia.
- **Versiones preliminares.** Debian reconoce que una versión de prueba es anterior a la estable correspondiente. Además, la compilación comprueba que el actualizador rechace paquetes de otra versión o arquitectura.

Si la 1.5.2 no muestra el diálogo de autorización, consulta la [guía de Debian](packaging/debian/README.md#actualizaciones) o instala el paquete de arriba una vez para incorporar la corrección.

## Actualizaciones desde la app en Mac y Debian

Al iniciar, Musica busca en segundo plano la última versión estable de GitHub. Si hay una nueva para tu equipo, muestra la versión y el tamaño de la descarga.

- **Actualizar y reiniciar** descarga el paquete, comprueba su tamaño y su suma SHA-256, guarda la cola y crea una copia de la biblioteca antes de instalarlo. Musica vuelve a abrirse al terminar.
- **Luego** cierra el aviso por esta sesión. En **Ajustes → Acerca de Musica** puedes retomar la actualización, pulsar **Buscar actualizaciones** o desactivar la búsqueda al iniciar. Esta sección también muestra la versión instalada y el crédito **by sp001**.

**Si usas la versión 1.5.1 o una anterior**, instala la última versión con uno de los botones de arriba. Desde la [versión 1.5.2](https://github.com/spcanales/Musica/releases/tag/v1.5.2) puedes actualizar desde la app.

<a href="assets/actualizaciones.png"><img src="assets/actualizaciones.png" width="100%" alt="Acerca de Musica en Ajustes, con el botón Buscar actualizaciones y la opción de consultar GitHub al iniciar"></a>

En macOS, Musica comprueba la firma local de la app y necesita permiso de escritura en la carpeta que la contiene. Si hace falta, muévela a `~/Applications`. En Debian, Musica selecciona el paquete para tu arquitectura y solicita autorización mediante `pkexec` para instalarlo con APT.

## Musica 1.5.1

Desde la [versión 1.5.1](https://github.com/spcanales/Musica/releases/tag/v1.5.1), **Fuente alternativa** queda al final del menú de cada canción, separada de **Quitar de la lista** por una línea. Así puedes quitar una canción de la playlist sin abrir el submenú al pasar el puntero. El cambio se aplica tanto al botón de tres puntos como al clic derecho.

## Novedades de Musica 1.5.0

La [versión 1.5.0](https://github.com/spcanales/Musica/releases/tag/v1.5.0) incorpora un ecualizador, recomendaciones para tus playlists y el estado de descarga de cada canción. Está disponible para Mac con Apple Silicon y Debian en AMD64 y ARM64.

### Ecualizador en tiempo real

Pulsa el icono de **tres deslizadores junto al volumen**. Puedes elegir Rock, Hip hop, House, Pop, Jazz, Clásica, Acústica o Voz. Las siete bandas permiten ajustar graves, medios y agudos entre −12 y +12 dB. Los cambios se oyen de inmediato, también durante los fundidos del modo DJ.

Pulsa **Activo** para comparar el sonido con y sin ecualización sin perder tu ajuste. **Restablecer** devuelve las bandas a cero.

<a href="assets/ecualizador.png"><img src="assets/ecualizador.png" width="100%" alt="Ecualizador de Musica abierto junto al control de volumen, con ocho perfiles y siete bandas de frecuencia"></a>

### Sugerencias para tus listas

Abre una playlist que hayas creado. Cada tarjeta explica por qué aparece esa canción. Pulsa la tarjeta para escucharla, **+** para añadirla o **Ver otras** para explorar más opciones. Si cierras **Vista de reproducción**, la lista conserva su ancho al elegir una canción o una sugerencia.

Musica aplica [ALS para feedback implícito](https://doi.org/10.1109/ICDM.2008.22) a las listas y sesiones de escucha de tu equipo. Combina las coincidencias entre temas y artistas con géneros, favoritos y canciones relacionadas. Descarta las pistas que ya están en la lista y los artistas bloqueados.

El historial se procesa localmente. Para las pistas en línea, Musica puede consultar el catálogo a partir de hasta tres canciones. En listas de archivos locales o Subsonic, solo busca por título y artista en YouTube Music si pulsas **Buscar en línea**.

<a href="assets/sugerencias.png"><img src="assets/sugerencias.png" width="100%" alt="Playlist Atardecer con sugerencias por estilo y artista, contador de descargas y estado de cada pista"></a>

### Descargas por canción

El contador junto a **Aleatorio** muestra cuántas pistas descargables están guardadas. Púlsalo para descargar las que faltan. Los archivos locales se identifican por separado.

| Estado | Qué puedes hacer |
|---|---|
| Sin descargar | Pulsa el estado para descargar solo esa canción. |
| En cola | La pista está esperando su turno. |
| Descargando… | Musica está guardando la pista. |
| Descargada | El archivo está disponible sin conexión. Puedes quitar la descarga desde el menú de la canción. |
| Reintentar | La descarga falló. Pasa el puntero para ver el motivo y pulsa para reintentarlo. |

Si mueves o borras el archivo, Musica actualiza el estado en segundo plano. La caché temporal de streaming se mantiene separada de las descargas.

## Búfer del modo DJ

La [versión 1.4.1](https://github.com/spcanales/Musica/releases/tag/v1.4.1) reduce los silencios entre canciones de YouTube Music y SoundCloud cuando la conexión tarda en responder.

- Musica da prioridad a la pista elegida para la mezcla y empieza a prepararla **hasta 45 segundos antes** del fundido.
- El búfer reserva audio para cubrir **todo el fundido y un segundo adicional**. Con un fundido de 12 segundos, prepara 13 segundos de audio.
- Si la pista siguiente tarda en llegar, Musica mantiene sonando la actual mientras tenga audio disponible. Si la conexión falla, vuelve a intentarlo.

En una [prueba con 82 pistas simuladas](macos/dj_buffer_smoke.py), la siguiente pista tardó 31 segundos en responder. Con un minuto por canción y 12 segundos de fundido, la 1.4.0 tuvo una espera de 7,18 segundos. La 1.4.1 completó la mezcla del segundo 48 al 60 **sin interrupciones**.

## Modo DJ

Pulsa el **disco junto a Repetir** para mezclar las canciones de tu lista.

- **Tiempo por canción.** Elige entre 10 segundos y 10 minutos, con accesos rápidos para tus duraciones favoritas.
- **Selección por ritmo.** Musica muestra los BPM en la cola y elige la pista pendiente con el tempo más cercano entre las analizadas.
- **Fundido de 1 a 12 segundos.** Si detecta un pulso estable en ambas pistas, alinea los pulsos cerca del centro de la mezcla sin cambiar la velocidad.
- **Vuelta al orden original.** Pulsa el disco de nuevo para continuar con la reproducción normal, incluso a mitad de un fundido.

<a href="assets/modo-dj.png"><img src="assets/modo-dj.png" width="100%" alt="Modo DJ activo en Musica con controles de duración, fundido y vista previa de los BPM de la siguiente pista"></a>

## Biblioteca y reproducción

<a href="assets/biblioteca.png"><img src="assets/biblioteca.png" width="100%" alt="Biblioteca de Musica con búsqueda local, canciones, álbumes, artistas y controles de reproducción"></a>

| Escuchar en línea | Cola de reproducción |
|:---:|:---:|
| [![Accesos a YouTube Music y SoundCloud](assets/inicio.png)](assets/inicio.png) | [![Pista actual y próximas canciones de la cola](assets/cola.png)](assets/cola.png) |

## Instalación

### Debian

Usa `dpkg --print-architecture` para elegir el paquete. Con el archivo en la carpeta actual, ejecuta `sudo apt install ./Musica-linux-$(dpkg --print-architecture).deb`. El paquete incluye el modo DJ, el motor de streaming y los controles multimedia MPRIS. Consulta la [guía de Debian](packaging/debian/README.md) para compilarlo desde el código fuente.

### macOS

1. Descarga el ZIP para **Mac con Apple Silicon** y descomprímelo.
2. Si ya usas Musica, cierra la app. Arrastra `Musica.app` a **Aplicaciones**.
3. Para el streaming directo y el inicio rápido, instala FFmpeg, Node.js y Python 3. Si usas Homebrew, ejecuta `brew install ffmpeg node python`.

El paquete tiene firma local ad hoc y carece de notarización de Apple. macOS puede mostrar una advertencia al abrirlo.

## Uso

Abre **Musica** y arrastra archivos o carpetas desde el explorador de archivos. El reproductor lee los originales donde están. Para actualizar las carpetas importadas, pulsa el icono de flechas junto a **Añadir canciones**. Cada pasada incorpora hasta 20.000 archivos nuevos. Se omiten entradas ocultas y enlaces simbólicos dentro de las carpetas.

En Debian, **Ctrl** corresponde a **⌘** en los siguientes atajos.

| Atajo | Acción |
|---|---|
| ⌘ O | Añadir canciones |
| ⇧ ⌘ O | Añadir carpeta |
| Espacio | Reproducir o pausar |
| ⌘ ← / → | Anterior o siguiente |
| ⌘ L | Enfocar búsqueda en línea |
| ⌘ , | Ajustes |

**Temporizador** pausa el audio al cabo de 15, 30, 45, 60 o 90 minutos. La búsqueda local admite varias palabras, mayúsculas y vocales sin tilde.

### Ajustes del modo DJ

Haz clic derecho en el disco para ajustar los tiempos sin activar ni desactivar DJ. Por defecto, cada canción suena un minuto, incluidos los 6 segundos de fundido. El fundido puede durar como máximo la mitad del tiempo elegido.

Si falta una referencia de ritmo fiable, Musica sigue el orden de la cola. El análisis en línea consume datos y, por defecto, se limita a ocho muestras nuevas por canción. En listas largas puedes activar **Analizar toda la lista en línea**.

**Precarga en modo DJ.** Funciona automáticamente, incluso con **Inicio rápido** desactivado. Si la red se retrasa, la canción actual puede superar el tiempo elegido para evitar un corte. Si llega al final antes de que haya audio disponible, aún puede haber una pausa.

## Streaming

Pulsa **YouTube Music** o **SoundCloud**, escribe en la barra superior y pulsa Intro. También puedes cambiar de servicio desde los filtros de búsqueda. La pestaña **Todo** combina resultados.

La app incluye el motor yt-dlp. Para el audio directo utiliza FFmpeg y para YouTube detecta Node.js desde Finder en `/opt/homebrew/bin` o `/usr/local/bin`. Si el servidor rechaza la conexión directa o FFmpeg falta, intenta el modo con caché. La selección de vídeo, la precarga completa y la radio automática vienen desactivadas. Puedes activarlas en el reproductor o los ajustes.

**Ajustes → Reproducción → Inicio rápido** viene activado. La app prepara en memoria hasta dos pistas durante la navegación, incluida la siguiente de la cola. Puede usar datos antes de pulsar Play. Las pistas preparadas caducan a los 75 segundos. Si pulsas Play mientras se prepara una pista, la app aprovecha esa misma petición.

Musica incluye en `macos/runtime` las dependencias del proceso auxiliar, que se comunica con Rust mediante tuberías privadas. En macOS utiliza Python 3 de Homebrew o, si falta, el ejecutable independiente de yt-dlp. En Debian utiliza Python 3 del sistema y los componentes instalados en `/usr/lib/musica`.

El catálogo y la disponibilidad dependen de los servicios externos, la región y la cuenta. Las letras en línea pueden enviar título, artista y álbum al proveedor. Usa solo contenido al que tengas derecho de acceso.

## Proyecto y licencia

Musica está basado en [Senthym](https://github.com/fabox-os/Senthym) de fabox-os. Esta adaptación parte de [Senthym 1.2.0](https://github.com/fabox-os/Senthym/tree/75accd2d0192870e605e7fb1908357f97f4d2fda) y conserva la [licencia GPL-3.0](LICENSE) y la [documentación original](UPSTREAM.md). Usa Rust y egui. En macOS integra CoreAudio y los controles multimedia mediante Swift. En Linux usa ALSA y MPRIS.

### Cambios de esta edición

- Arranque en español con tema Musica, pantalla local y carga diferida del catálogo.
- Importación en segundo plano con deduplicación por ruta y búsqueda indexada en memoria.
- Dibujo de filas visibles y límite de caché de texturas de 72 MiB, con margen temporal para las carátulas en pantalla.
- Salida directa a CoreAudio para estéreo Float32. La salida se suspende en pausa.
- Se guarda el progreso por separado y se conservan hasta 300 pistas de la cola alrededor de la canción activa.
- Radio automática desactivada de inicio. Las actualizaciones se obtienen de [spcanales/Musica](https://github.com/spcanales/Musica/releases) y se instalan con tu confirmación.

En macOS los datos se guardan en `~/Library/Application Support/Musica` y `~/Library/Caches/Musica`. En Linux se usan las rutas XDG de datos y caché, normalmente `~/.local/share/Musica` y `~/.cache/Musica`.

## Compilación

Para Debian, sigue la [guía de compilación para AMD64 y ARM64](packaging/debian/README.md#compilar-desde-el-código-fuente). Para Android, consulta [Compilar el APK](android/README.md#compilar).

### macOS

Requiere Rust estable, Cargo, Xcode con Swift y las herramientas de desarrollo de macOS. Desde la raíz del proyecto en un Mac Apple Silicon ejecuta

```sh
./macos/build.sh
MUSICA_HOME="$PWD/target/test-data" cargo test --release --locked
```

Si hace falta, el script obtiene yt-dlp de su repositorio oficial y verifica la suma SHA-256. Se generan `dist/Musica.app` y `dist/Musica-arm64.zip`. Para reemplazar una instalación previa cierra primero la aplicación y copia el paquete nuevo desde Finder.

## Publicación con GitHub Actions

Al crear un tag de versión, [Musica para macOS, Debian, Android e iOS](https://github.com/spcanales/Musica/actions/workflows/macos.yml) ejecuta las pruebas y compila en paralelo para Apple Silicon, Debian AMD64, Debian ARM64 y Android ARM64. Verifica la firma local del Mac e instala y comprueba cada paquete en Debian 12. El tag determina la versión. En Android comprueba los filtros y el detector de BPM en Rust, compila y firma el APK y verifica el certificado, la versión y la arquitectura. En el mismo Mac compila el motor Rust para iPhone y simulador ARM64. Después abre el ZIP de Xcode y compila ambas variantes sin certificados de Apple. La publicación espera a que pasen todas las comprobaciones.

Cuando GitHub no consigue asignar un equipo Apple Silicon, [el flujo de reintento](.github/workflows/retry-macos.yml) vuelve a solicitar solo el trabajo de macOS e iOS hasta dos veces. Conserva las compilaciones de Debian y Android.

Cada release incluye `Musica-arm64.zip`, `Musica-linux-amd64.deb`, `Musica-linux-arm64.deb`, `Musica-android-arm64.apk` y `Musica-iOS-Xcode.zip` con sus sumas SHA-256. Los cinco botones de descarga apuntan siempre a la última versión estable.

Para publicar desde el commit actual, sustituye el número de ejemplo por la versión nueva y envía el tag.

```sh
git tag v1.5.6
git push origin v1.5.6
```

También se admiten tags sin la `v`. Los sufijos como `-beta.1` y `-rc.1` crean versiones preliminares. Para probar la compilación sin publicar, selecciona **Actions → Musica para macOS, Debian, Android e iOS → Run workflow**. Marca **Compilar solo el proyecto de iOS** o **Compilar solo el APK para Android** para probar una plataforma. Los archivos generados quedan disponibles como artefactos durante siete días.

## Pruebas locales

Prueba opcional de la app compilada con biblioteca temporal, audio silencioso y tres aperturas de la ventana

```sh
python3 macos/smoke.py
```

Para comprobar la recuperación sin DJ, ejecuta `python3 -B macos/stream_recovery_smoke.py target/release/musica` después de compilar. Usa una biblioteca temporal y simula cortes de conexión en la cuarta pista sin contactar con servicios externos. Añade `--tail` para centrar la prueba en los últimos dos segundos y en el redondeo de la duración.

Para comprobar la selección por BPM y la desactivación de DJ durante un fundido con pulsos sintéticos a volumen cero, ejecuta `python3 macos/dj_smoke.py`.

Para simular una conexión lenta o un bloqueo tras el primer paquete, ejecuta `python3 -B macos/dj_buffer_smoke.py`. Añade `--long` para probar 82 pistas sintéticas con un minuto por canción y 12 segundos de fundido. La prueba comprueba que el mezclador reciba audio durante toda la transición.

Prueba de integración de streaming con dos fragmentos de voz de la NASA, sin cuenta y con el volumen de la app a cero

```sh
python3 macos/stream_smoke.py
python3 -B macos/dj_smoke.py --stream
python3 -B macos/latency.py --installed cold prepared joined startup resume
```

Omite `--installed` para medir la copia de `dist`. `first_pcm` mide los milisegundos desde la orden de reproducción hasta el primer bloque consumido por CoreAudio. `cold` pulsa Play sin preparar la pista, cuatro segundos después de abrir la app. `prepared` espera a que haya audio, `joined` pulsa durante la preparación, `startup` pulsa al abrir y `resume` prueba una pista preparada desde una posición guardada. `app_ms` indica cuánto tiempo llevaba abierta la ventana al pulsar Play.

El icono de Musica se creó con la herramienta integrada image_gen. [Icono](assets/Musica.png) · [Prompt](assets/icon-prompt.txt) · [Motor de streaming](https://github.com/yt-dlp/yt-dlp)
