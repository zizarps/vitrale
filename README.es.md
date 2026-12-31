# Vitrale

Optimizador de sistemas open source para Windows y Linux, escrito en Rust. Muestra lo que mide, explica lo que cambia y puede deshacerlo.

[English](README.md) · [Português](README.pt-BR.md) · [简体中文](README.zh-CN.md)

> **Desarrollo inicial.** La línea de comandos y la aplicación de escritorio funcionan en Windows 11. Linux no se ha probado en equipos reales. Consulta la [hoja de ruta](ROADMAP.md).

## Instalar

- **Windows 10 u 11**: descarga [Vitrale-setup.exe](https://github.com/zizarps/vitrale/releases/latest/download/Vitrale-setup.exe) y ábrelo. No necesita permisos de administrador.
- **Linux**: descarga el `.AppImage`, `.deb` o `.rpm` de la [última versión](https://github.com/zizarps/vitrale/releases/latest).
- **Solo línea de comandos**: los archivos `portable` de esa misma página no necesitan instalación.

El programa aún no tiene certificado de Windows, así que puede aparecer un aviso. Elige **Más información** y luego **Ejecutar de todas formas**.

El instalador de Windows y el AppImage se actualizan solos. Puedes desactivarlo en los ajustes.

## Qué funciona hoy

- **Información del sistema**: sistema operativo, procesador, memoria, gráficas, volúmenes y alimentación.
- **Monitorización en vivo**: procesador por núcleo, memoria, paginación, uso de GPU y memoria de vídeo, discos, red, batería y procesos más activos. La temperatura y el consumo de NVIDIA son opcionales.
- **Procesos**: lista, búsqueda, orden y árbol.
- **Optimizaciones** para juegos, rendimiento, batería y privacidad. Cada una muestra los valores exactos, guarda los anteriores y los restaura.
- **Juegos**: optimizaciones activas solo mientras el juego se ejecuta.
- **Limpieza** de temporales antiguos, volcados de errores y cachés.
- **Programas de inicio** y aplicaciones instaladas.
- **Diagnóstico** basado en mediciones.
- **Capacidades**: qué lecturas admite este equipo, comprobadas al hacerlas.
- **Línea de comandos** en inglés, español y portugués de Brasil, con `--json` para scripts.
- **Modo portable**: todos los datos quedan junto al programa.

Una lectura no disponible se muestra con su motivo, nunca como un cero.

## Uso

```sh
vitrale info
vitrale status
vitrale monitor --interval 2000
vitrale processes --sort memory --limit 10
vitrale processes --tree
vitrale capabilities
vitrale diagnose
vitrale config show
vitrale config set language es
```

Los comandos que cambian algo muestran una vista previa hasta que añades `--yes`:

```sh
vitrale optimizations
vitrale apply --profile privacy
vitrale apply --profile privacy --yes
vitrale history
vitrale restore --all
vitrale clean
vitrale startup list
vitrale games add juego.exe
vitrale games watch
```

La limpieza es la única acción que no se puede deshacer. Activar o desactivar un programa de inicio, restaurar y editar juegos tienen efecto inmediato.

Añade `--json` a cualquier comando. `vitrale help` muestra todas las opciones.

Para el **modo portable**, crea un archivo vacío llamado `portable.marker` junto al programa. Los datos se guardarán en una carpeta `data` a su lado.

## Compilar

Necesitas [Rust](https://rustup.rs) 1.95 o posterior.

```sh
cargo build --release
```

El programa queda en `target/release/vitrale`. La [guía de desarrollo](docs/DEVELOPMENT.md) explica cómo compilar en Windows sin Visual Studio.

## Lo que nunca hará

Desactivar el antivirus, el firewall o las actualizaciones de seguridad. "Liberar" RAM. Limpiar el registro. Eliminar servicios en bloque. Aplicar ajustes sin fundamento técnico. Recopilar telemetría.

## Documentación

La documentación técnica está en inglés, en [docs](docs/ARCHITECTURE.md). Para colaborar, consulta [CONTRIBUTING](CONTRIBUTING.md).

## Licencia

El código fuente está bajo licencia [MIT](LICENSE).

Los recursos de terceros mantienen su propia licencia y no están cubiertos por MIT:

- Iconos: [Solar Icon Set](https://github.com/480-Design/Solar-Icon-Set) de 480 Design, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)
- Fuentes: Inter y Sora, [SIL Open Font License 1.1](https://openfontlicense.org)
