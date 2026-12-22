<img src="assets/icon.png" alt="" width="96">

# Moonly Presence

App de escritorio para Windows que personaliza tu estado de Discord (Rich Presence).

- Nombre, detalles, estado, grupo, tiempo, dos imágenes, enlaces y dos botones
- Vista previa mientras escribes
- Varios perfiles, guardados en tu equipo
- Reconexión automática e inicio con Windows
- Se actualiza sola
- Al cerrar la ventana sigue en la bandeja; para salir, clic derecho en su icono y **Salir**
- Escrita en Rust, en un único ejecutable

## Uso

1. Crea una aplicación en el [portal de Discord](https://discord.com/developers/applications) y copia su **Application ID**.
2. Pégalo en Moonly Presence, rellena los campos y pulsa **Conectar**.

La app de escritorio de Discord tiene que estar abierta.

## Actualizaciones

La app instalada consulta la última versión publicada en este repositorio al abrirse y cada 4 horas. Descarga el ejecutable, comprueba su huella SHA-256 y lo sustituye: en la bandeja lo hace sola; con la ventana abierta, espera a que pulses **Reiniciar y actualizar**.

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
