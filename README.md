# Musica 1.3.0 para macOS

Musica es un reproductor en Rust para Mac con Apple Silicon. Reproduce archivos locales y permite buscar y escuchar audio de YouTube Music y SoundCloud. Usa egui, CoreAudio y un puente Swift para los controles multimedia de macOS.

**Basado en [Senthym](https://github.com/fabox-os/Senthym) de fabox-os.** Esta adaptación parte de [Senthym 1.2.0](https://github.com/fabox-os/Senthym/tree/75accd2d0192870e605e7fb1908357f97f4d2fda) y conserva la [licencia GPL-3.0](LICENSE) y la [documentación original](UPSTREAM.md).

## Uso

Abre **Musica** y arrastra archivos o carpetas desde Finder. El reproductor lee los originales donde están. Para actualizar las carpetas importadas, pulsa el icono de flechas junto a **Añadir canciones**. Cada pasada incorpora hasta 20.000 archivos nuevos. Se omiten entradas ocultas y enlaces simbólicos dentro de las carpetas.

| Atajo | Acción |
|---|---|
| ⌘ O | Añadir canciones |
| ⇧ ⌘ O | Añadir carpeta |
| Espacio | Reproducir o pausar |
| ⌘ ← / → | Anterior o siguiente |
| ⌘ L | Enfocar búsqueda en línea |
| ⌘ , | Ajustes |

**Temporizador** pausa el audio al cabo de 15, 30, 45, 60 o 90 minutos. La búsqueda local admite varias palabras, mayúsculas y vocales sin tilde.

## Streaming

Pulsa **YouTube Music** o **SoundCloud**, escribe en la barra superior y pulsa Intro. También puedes cambiar de servicio desde los filtros de búsqueda. La pestaña **Todo** combina resultados.

La app incluye el motor yt-dlp. Para el audio directo utiliza FFmpeg y para YouTube detecta Node.js desde Finder en `/opt/homebrew/bin` o `/usr/local/bin`. Si el servidor rechaza la conexión directa o FFmpeg falta, intenta el modo con caché. La selección de vídeo, la precarga completa y la radio automática vienen desactivadas. Puedes activarlas en el reproductor o los ajustes.

**Ajustes → Reproducción → Inicio rápido** viene activado. La app prepara en memoria hasta tres pistas durante la navegación, incluido el siguiente audio de la cola. Puede usar datos antes de pulsar Play. Las pistas preparadas caducan a los 75 segundos. Si pulsas Play mientras se prepara una pista, la app aprovecha esa misma petición.

La versión 1.3 incluye en `macos/runtime` las dependencias del proceso auxiliar, que se comunica con Rust mediante tuberías privadas. Utiliza Python 3 de Homebrew. Si falta, se usa el ejecutable independiente de yt-dlp, que puede tardar más en arrancar.

El catálogo y la disponibilidad dependen de los servicios externos, la región y la cuenta. Las letras en línea pueden enviar título, artista y álbum al proveedor. Usa solo contenido al que tengas derecho de acceso.

## Cambios de esta edición

- Arranque en español con tema Musica, pantalla local y carga diferida del catálogo.
- Importación en segundo plano con deduplicación por ruta y búsqueda indexada en memoria.
- Dibujo de filas visibles y límite de caché de texturas de 160 MiB, con margen temporal para las carátulas en pantalla.
- Salida directa a CoreAudio para estéreo Float32. La salida se suspende en pausa.
- Se guarda el progreso por separado y se conservan hasta 300 pistas de la cola alrededor de la canción activa.
- Radio automática desactivada de inicio. La actualización de la app original queda desactivada para conservar esta edición.

Los datos se guardan en `~/Library/Application Support/Musica` y `~/Library/Caches/Musica`. La instalación utiliza firma local ad hoc y carece de notarización de Apple.

## Compilación

Requiere Rust estable, Cargo, Xcode con Swift y las herramientas de desarrollo de macOS. Desde la raíz del proyecto en un Mac Apple Silicon ejecuta

```sh
./macos/build.sh
MUSICA_HOME="$PWD/target/test-data" cargo test --release --locked
```

Si hace falta, el script obtiene yt-dlp de su repositorio oficial y verifica la suma SHA-256. Se generan `dist/Musica.app` y `dist/Musica-arm64.zip`. Para reemplazar una instalación previa cierra primero la aplicación y copia el paquete nuevo desde Finder.

Prueba opcional de la app compilada con biblioteca temporal, audio silencioso y tres aperturas de la ventana

```sh
python3 macos/smoke.py
```


Prueba de integración de streaming con dos fragmentos de voz de la NASA, sin cuenta y con el volumen de la app a cero

```sh
python3 macos/stream_smoke.py
python3 -B macos/latency.py --installed cold prepared joined startup resume
```

Omite `--installed` para medir la copia de `dist`. `first_pcm` mide los milisegundos desde la orden de reproducción hasta el primer bloque consumido por CoreAudio. `cold` pulsa Play sin preparar la pista, cuatro segundos después de abrir la app. `prepared` espera a que haya audio, `joined` pulsa durante la preparación, `startup` pulsa al abrir y `resume` prueba una pista preparada desde una posición guardada. `app_ms` indica cuánto tiempo llevaba abierta la ventana al pulsar Play.

El icono de Musica se creó con la herramienta integrada image_gen. [Icono](assets/Musica.png) · [Prompt](assets/icon-prompt.txt) · [Motor de streaming](https://github.com/yt-dlp/yt-dlp)
