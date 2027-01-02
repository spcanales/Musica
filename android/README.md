# Musica para Android · by sp001

[Descargar Musica para Android](https://github.com/spcanales/Musica/releases/latest/download/Musica-android-arm64.apk) · [SHA-256](https://github.com/spcanales/Musica/releases/latest/download/Musica-android-arm64.apk.sha256)

Para teléfonos **ARM64 con Android 8.0 o posterior**. Abre el APK en el teléfono y confirma la instalación. El paquete firmado `local.musica.player` conserva la cola y los ajustes al instalar una actualización compatible. La alpha de prueba usa otro identificador (`local.musica.player.alpha`) y conserva sus propios datos.

## Novedades del APK actualizado de la 1.5.5

Si tienes la primera compilación 1.5.5, [descarga el APK actualizado](https://github.com/spcanales/Musica/releases/download/v1.5.5/Musica-android-arm64.apk) e instálalo sobre la app existente. Conserva la cola y los ajustes. El actualizador solo avisa de versiones superiores. El [código fuente de este APK](https://github.com/spcanales/Musica/tree/124730162fc14b370c06dd2098c3de4a7adc31b9/android) es posterior al tag original.

- Abre **Listas** junto al icono de carpeta. Crea una lista, guarda la cola o abre **Tus me gusta**. En el menú de cada pista puedes cambiar el orden, quitarla o añadirla a otra lista.
- Las sugerencias combinan artistas y pistas relacionadas con otras listas y la cola mediante ALS local. Pulsa **▶** para escuchar, **+** para añadir sin interrumpir y **×** para volver a la pista anterior. Mantén pulsada una sugerencia para descartarla.
- Pulsa la flecha de descarga en la cola, o usa el menú de la lista, para guardar audio autorizado de un enlace directo HTTPS de hasta 250 MB. Para pistas de catálogo puedes vincular tu propio enlace a un archivo autorizado. Las URL temporales de streaming no se guardan. El progreso permite cancelar. Pulsa la marca para eliminar una copia de **Listas → Descargas**.
- Toca el corazón para marcar favoritos, la flecha del reproductor para compactarlo y los controles laterales para alternar orden aleatorio y repetición. DJ tiene prioridad sobre ambos modos.
- Al escribir en la búsqueda aparecen artistas, canciones y frases. Usa **↖** para completar una consulta.

<p align="center">
  <img src="../assets/android-search.png" width="31%" alt="Autocompletado">
  <img src="../assets/android-playlist.png" width="31%" alt="Lista y escucha previa">
  <img src="../assets/android-offline.png" width="31%" alt="Descargas y controles de reproducción">
</p>

## Uso

1. Elige **YouTube Music** o **SoundCloud**, escribe una búsqueda y pulsa la flecha. También puedes pegar un enlace HTTPS, compartirlo desde otra aplicación o elegir archivos con el icono de carpeta.
2. Pulsa una fila para reproducirla. Usa **+** para añadir una pista sin interrumpir la actual o **Añadir todo** para añadir los resultados. En **Cola** puedes quitar pistas y ajustar el BPM desde los tres puntos.
3. Pulsa **DJ** para elegir el tiempo por canción (10 segundos a 5 minutos) y el fundido (1 a 12 segundos, como máximo la mitad del tiempo elegido). Activa DJ con dos o más pistas.
4. **DJ → Desactivar DJ** cancela la mezcla y recupera el orden de la cola. El reproductor mantiene la posición y guarda la cola entre sesiones.
5. Pulsa el icono de **tres deslizadores** junto a DJ para ecualizar en tiempo real. Elige Rock, Hip hop, House, Pop, Jazz, Clásica, Acústica o Voz. Cada banda admite de −12 a +12 dB. Puedes desactivar el efecto sin perder la curva o pulsar **Restablecer** para volver a cero.

## Actualizar desde Musica

**Si tienes la 1.5.4**, instala el [APK de la 1.5.5](https://github.com/spcanales/Musica/releases/download/v1.5.5/Musica-android-arm64.apk) sobre la instalación anterior una vez. Conserva la cola, la posición y tus ajustes. Desde la 1.5.5 puedes actualizar dentro de la app. [Ver las capturas](../README.md#musica-155--actualizaciones-en-android).

Al iniciar, Musica consulta en segundo plano la [última versión estable en GitHub](https://github.com/spcanales/Musica/releases/latest). Solo descarga el APK al pulsar **Actualizar**. Puedes elegir **Luego** y retomarlo al tocar el icono o el nombre de Musica. En **Acerca de Musica** también puedes desactivar **Buscar al iniciar** o pulsar **Buscar actualizaciones**.

La app comprueba el tamaño, la suma SHA-256, la identidad del paquete, la firma, la arquitectura y la versión. Si aparece **Abrir ajustes de instalación**, permite la instalación desde Musica y vuelve a la app. Confirma la actualización en Android. Cuando termine, pulsa **Abrir** para recuperar la cola. El audio se interrumpe durante la instalación.

El panel incluye **by sp001**, los créditos de Senthym y sus bibliotecas, un enlace al código fuente y el texto completo de la **GNU GPL-3.0** disponible sin conexión.

## Alcance

- Audio local, enlaces directos HTTPS, listas M3U y audio HLS. Las listas de los proveedores se importan desde la primera página disponible. Los enlaces directos se guardan en la cola local. Evita pegar enlaces con secretos.
- Búsqueda y streaming de contenido público permitido mediante [NewPipeExtractor](https://github.com/TeamNewPipe/NewPipeExtractor). El acceso depende de la región, la disponibilidad del servicio y los formatos. No incluye inicio de sesión, contenido privado ni audio protegido por DRM.
- Dos reproductores [Media3](https://developer.android.com/media/media3/exoplayer) con precarga, controles multimedia y reproducción en segundo plano. El DJ espera a que la siguiente pista tenga audio preparado. Si falla el acceso a una pista, puede ser necesario reintentar.
- El detector de tempo y el cálculo del inicio del fundido se comparten con escritorio en [Rust](../src/audio/beat.rs). La app mantiene el tono original. Busca el BPM más cercano entre las pistas analizadas y sigue el orden de la cola si no hay una estimación fiable. Limita el análisis a cinco pistas nuevas por turno y a 1 MiB de audio por pista remota, además de la precarga. El análisis HLS se limita a listas finitas sin cifrar.
- Cada reproductor procesa audio PCM de 16 bits mono o estéreo con el [ecualizador de escritorio](../src/audio/eq_dsp.rs). Los filtros cambian en 15 ms, con memoria independiente por pista. Otros formatos de salida se reproducen sin ecualizar.
- Las listas, los favoritos y las descargas se guardan en este dispositivo.

## Compilar

En macOS o Linux se necesita JDK 17, Android SDK 36, Build Tools 36.0.0, NDK 28.2.13676358 y Rust con el destino Android ARM64. Desde la raíz del repositorio, con `ANDROID_HOME` configurado, ejecuta

```sh
rustup target add aarch64-linux-android
cd android
./gradlew :app:assembleDebug :app:assembleRelease :app:lintRelease
```

La compilación de prueba se guarda en `app/build/outputs/apk/debug/app-debug.apk` con el identificador `local.musica.player.debug`. La variante de distribución genera `app/build/outputs/apk/release/app-release-unsigned.apk`, que debe firmarse antes de instalarse.

### Firma y publicación

El [flujo de Actions](../.github/workflows/macos.yml) compila las cuatro plataformas al crear un tag de versión. Para comprobar solo el APK, ejecuta el flujo manualmente con `android_only`. La ejecución manual guarda el artefacto sin publicarlo. El código de versión ordena cada versión estable después de sus preliminares.

La firma usa un almacén PKCS12 con alias `musica` y la misma contraseña para el almacén y la clave. Configura los secretos de Actions `MUSICA_ANDROID_KEYSTORE` (archivo en Base64) y `MUSICA_ANDROID_PASSWORD`. El paso de firma verifica la huella pública de [signing.sha256](signing.sha256). Conserva una copia de seguridad privada de la clave y su contraseña. Cambiar de firma impediría actualizar instalaciones existentes.

Para firmar localmente desde la raíz, coloca `release.p12` y `password` en una carpeta privada fuera del repositorio, indicada por `MUSICA_SIGN_DIR` (por defecto `~/.android/musica`). Ejecuta `bash android/sign.sh 1.5.5` con la versión compilada. Obtendrás `dist/Musica-android-arm64.apk` y su suma SHA-256.

## Pruebas

Desde la raíz del proyecto, prueba el motor DSP sin conexión.

```sh
mkdir -p target
rustc --edition=2021 --test android/native/mix.rs -o target/test-android-mix
target/test-android-mix
```

Para la integración usa solo un emulador ARM64 desechable. Las pruebas sustituyen la cola de la aplicación de depuración. Con Python 3 y FFmpeg, ejecuta `python3 android/tests/streams.py` en una terminal y en otra ejecuta

```sh
adb reverse tcp:18654 tcp:18654
cd android
./gradlew :app:connectedDebugAndroidTest :app:lintDebug
adb reverse --remove tcp:18654
```

El servidor local genera pulsos de 120, 80 y 122 BPM, una pista con retraso y segmentos HLS. Solo la variante de depuración admite HTTP en 127.0.0.1. Cuatro pruebas en línea consultan los dos catálogos y comprueban la reproducción de fragmentos de voz de la NASA. El resto prueba el fundido, el orden de la cola, el análisis de BPM, la reproducción en segundo plano, los perfiles guardados y la ganancia aplicada por los dos procesadores. Las pruebas del actualizador comprueban la selección de versiones, el origen del APK, la integridad de la descarga, el acceso a los archivos y la licencia incluida.

Probamos dos rutas de actualización en un Pixel 6a virtual con Android 16.

- **Desde Musica 1.5.5-rc.1.** Al iniciar, la app detectó la [versión estable 1.5.5](https://github.com/spcanales/Musica/releases/tag/v1.5.5). Tras actualizar desde Musica, comprobamos que el APK instalado coincidía con el publicado en GitHub y que se conservaron la cola, la posición, el perfil House y los tiempos del modo DJ.
- **Desde Musica 1.5.4.** Instalamos el APK de la 1.5.5 sobre la versión anterior sin desinstalarla. El perfil Jazz se mantuvo activo al abrir la nueva versión.

Basado en [Senthym](https://github.com/fabox-os/Senthym) de fabox-os. [GPL-3.0](../LICENSE).
