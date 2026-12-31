# Musica para Debian

Los paquetes incluyen la biblioteca local, el modo DJ, los controles multimedia MPRIS y el motor de streaming de YouTube Music y SoundCloud. Funcionan en escritorios X11 y Wayland. Se necesita Python 3.11 o posterior.

## Instalación

Ejecuta `dpkg --print-architecture` para identificar la arquitectura. Abre una terminal en la carpeta de la descarga y usa el comando que corresponda.

| Arquitectura | Equipo | Instalación |
|---|---|---|
| `amd64` | Intel o AMD de 64 bits | `sudo apt install ./Musica-linux-amd64.deb` |
| `arm64` | ARM de 64 bits | `sudo apt install ./Musica-linux-arm64.deb` |

Si tienes el archivo de verificación junto al paquete, ejecuta `sha256sum -c Musica-linux-$(dpkg --print-architecture).deb.sha256` antes de instalarlo.

Abre **Musica** en el menú de aplicaciones o ejecuta `musica`. Arrastra una carpeta de música o pulsa **Ctrl + O**. Para mezclar una lista, pulsa el disco junto a **Repetir**. El clic derecho ajusta los tiempos. Las teclas multimedia funcionan mediante D-Bus. Si tienes playerctl, puedes probar `playerctl -p musica play-pause`.

APT instala FFmpeg y las bibliotecas necesarias. Usa el portal de archivos y el servidor de audio de tu escritorio. Para algunos vídeos de YouTube puede hacer falta un entorno JavaScript compatible con yt-dlp. La disponibilidad de los catálogos depende de cada servicio.

## Actualizaciones

Desde la versión 1.5.2, Musica busca la última versión estable en GitHub al abrirse. También puedes consultarla en **Ajustes → Acerca de Musica → Buscar actualizaciones**. Pulsa **Actualizar y reiniciar** para descargar el paquete de tu arquitectura. Musica verifica su suma SHA-256, el nombre, la versión y la arquitectura antes de solicitar autorización mediante `pkexec` para instalarlo con APT.

A partir de la versión 1.5.3, el paquete requiere `pkexec` y el actualizador usa el agente de Polkit del escritorio. Si cancelas la autorización, conservas la versión instalada. Si el diálogo no aparece, comprueba que el agente esté activo en tu sesión. En un escritorio mínimo sin agente puedes instalar `pkexec` y `lxpolkit` con `sudo apt install pkexec lxpolkit`, iniciar `lxpolkit` con tu usuario y volver a pulsar **Buscar actualizaciones**.

Antes de instalar, Musica guarda la cola y crea `library.json.before-update` junto a la biblioteca. Después de reiniciarse, **Acerca de Musica** muestra la nueva versión.

Si prefieres instalar manualmente o usas una versión anterior a la 1.5.2, descarga el nuevo paquete y repite el comando de instalación de tu arquitectura.

Los datos y la caché se guardan de forma predeterminada en `~/.local/share/Musica` y `~/.cache/Musica`. Para desinstalar sin borrar tus datos, ejecuta `sudo apt remove musica`.

## Compilar desde el código fuente

En Debian 12 con Rust estable instalado mediante rustup, desde la raíz del repositorio, ejecuta

```sh
sudo apt install build-essential pkg-config libasound2-dev desktop-file-utils python3
./packaging/debian/build.sh
```

El script genera el paquete de la arquitectura local y su suma SHA-256 en `dist/`. Para compilar también para AMD64 desde Debian ARM64, utiliza un entorno de compilación con ambas arquitecturas.

```sh
sudo dpkg --add-architecture amd64
sudo apt update
sudo apt install gcc-x86-64-linux-gnu libc6-dev-amd64-cross libasound2-dev:amd64
rustup target add x86_64-unknown-linux-gnu
./packaging/debian/build.sh arm64 amd64
```

Musica se basa en [Senthym](https://github.com/fabox-os/Senthym) de fabox-os y mantiene la licencia GPL-3.0.
