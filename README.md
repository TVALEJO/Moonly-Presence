<img src="assets/icon.png" alt="" width="96">

# Moonly Presence

App de escritorio para Windows que personaliza tu estado de Discord (Rich Presence).

- Nombre, detalles, estado, grupo, tiempo, dos imágenes, enlaces y dos botones
- Vista previa de tu perfil y de la lista de miembros: pulsa una parte para editarla
- Varios perfiles, guardados en tu equipo
- **Perfiles que cambian solos** al abrir un juego o programa, o según la hora
- **Textos vivos:** la canción que suena, el juego, la hora, el uso de CPU y RAM, y frases que rotan
- **Comparte un perfil** copiando un código, y empieza desde plantillas
- **Importa** lo que tengas en CustomRP
- Reconexión automática e inicio con Windows
- Se actualiza sola
- **Prioridad máxima:** tu presencia se queda por encima de los juegos
- Sigue en la bandeja al cerrar la ventana, si quieres
- Escrita en Rust, en un único ejecutable

## Uso

1. Crea una aplicación en el [portal de Discord](https://discord.com/developers/applications) y copia su **Application ID**.
2. Pégalo en **ID de Discord**, rellena las demás pestañas y pulsa **Conectar**.

La app de escritorio de Discord tiene que estar abierta.

## Perfiles automáticos

En **Automático** eliges qué perfil se usa mientras un programa está abierto o entre dos horas. Si se cumplen varias reglas, manda la que esté más arriba; cuando no se cumple ninguna, vuelve el perfil que conectaste. Funciona también desde la bandeja, siempre que estés conectado.

## Textos que cambian solos

| Escribe | Muestra |
| --- | --- |
| `{juego}` | El nombre que pusiste en la regla, o el del programa |
| `{canción}` y `{artista}` | Lo que suena en tu PC, según los controles multimedia de Windows |
| `{hora}` y `{fecha}` | La hora y el día actuales |
| `{cpu}` y `{ram}` | El uso del procesador y de la memoria |

Discord limita los cambios, así que los textos se renuevan cada 15 segundos como mucho.

## Compartir e importar

El botón de compartir, junto al nombre del perfil, copia un código con todos sus datos, incluido el ID de aplicación. Quien lo recibe lo pega en **Importar** y ve el contenido antes de añadirlo. No pasa por ninguna web.

En **Importar** también puedes traer lo que tengas puesto en CustomRP o un archivo `.crp`, que además se puede arrastrar a la ventana.

## Privacidad

- No hay cuentas ni estadísticas. Los perfiles se guardan en `%APPDATA%\Moonly Presence`.
- Los nombres de los programas abiertos solo se miran si tienes reglas de ese tipo. La canción, la CPU y la memoria, solo si usas sus textos.
- La app se comunica con Discord, con GitHub para actualizarse y con las webs de las imágenes que pongas.

## Prioridad sobre los juegos

Cuando hay varias actividades, Discord elige cuál enseña según su tipo: *Compitiendo* va antes que *En directo*, *Jugando*, *Escuchando* y *Viendo*. Los juegos salen como *Jugando*, así que Moonly Presence usa *Compitiendo* para quedar por encima. Si prefieres elegir otro tipo, desactiva la **Prioridad máxima** en **Ajustes**; en ese caso un juego puede quitarle el sitio.

## Actualizaciones

La app instalada consulta la última versión publicada en este repositorio al abrirse y cada 4 horas. Descarga el ejecutable, comprueba su huella SHA-256 y lo sustituye: en la bandeja lo hace sola, salvo que lo desactives en **Ajustes**; con la ventana abierta, espera a que pulses **Reiniciar y actualizar**.

## Desarrollo

Necesitas [Rust](https://rustup.rs) y un compilador para Windows: las Build Tools de Visual Studio, o la variante `x86_64-pc-windows-gnu` con [WinLibs](https://winlibs.com).

```
cargo run               # abre la app sin instalarla
cargo test              # pruebas
cargo build --release   # crea target/release/Moonly-Presence.exe
```

El ejecutable final es también el instalador: al abrirlo fuera de su carpeta se instala para el usuario actual. Con `--portable` se abre sin instalarse.

### Publicar una versión

1. Cambia `version` en `Cargo.toml` y compila sin incluir las rutas de tu equipo (PowerShell):

   ```powershell
   $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$HOME=~$([char]0x1f)--remap-path-prefix=$PWD=."
   cargo build --release
   ```

2. Crea en GitHub la versión `vX.Y.Z`, con el mismo número, y sube el ejecutable con el nombre exacto `Moonly-Presence-Instalador.exe`.

Moonly Presence no está afiliada a Discord.
