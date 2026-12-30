# Progreso

Actualizado: 2026-12-30. Leer esto primero al retomar el proyecto.

## Estado

| Fase | Estado |
| --- | --- |
| 0. Planificación | Hecha |
| 1. Fundaciones | Hecha. El CI pasa en Windows y Linux |
| 2. Información y monitorización | Hecha en Windows 11; en Linux solo las pruebas del CI |
| 3. Motor de cambios | Hecha |
| 4. Limpieza y mantenimiento | Hecha: temporales, volcados, cachés, inicio y lista de aplicaciones |
| 5. Optimizaciones y perfiles | Hecha: 8 en Windows y 4 en Linux |
| 6. Juegos y diagnóstico | Hecha |
| 7. Interfaz gráfica | Las siete secciones funcionan en Windows 11 con el diseño de Figma. Falta probarla en Linux |
| 8. Distribución | Paquete portable probado. Instaladores y publicación escritos, sin publicar nada |

Todo cambio muestra antes una vista previa, guarda los valores anteriores y se puede
restaurar. La única excepción es la limpieza, que borra de forma permanente.

Arquitectura: [ARCHITECTURE.md](ARCHITECTURE.md). Contrato para la interfaz: [FRONTEND_INTEGRATION.md](FRONTEND_INTEGRATION.md).

## Decisiones con motivo

- **GPU propia en Windows**: `sysinfo` 0.40 informa la VRAM del propio proceso y
  suma todos los motores. Se usan contadores PDH y el motor más ocupado.
- **CPU por proceso**: `sysinfo` daba valores muy bajos en Windows. Se calcula
  con el tiempo acumulado. Hay prueba de regresión.
- **Paginación**: `sysinfo` daba 0 con 765 MiB en uso. Se usa el contador PDH.
- **Temperatura de CPU en Windows**: no se ofrece. La zona ACPI del equipo de
  prueba marca 28 °C, que no es la CPU; leerla bien exige un driver de kernel.
- **NVML desactivado por defecto**: consultarlo puede mantener despierta la GPU
  dedicada de un portátil. Se activa con `monitoring.nvidia_sensors`.
- **Sin permisos de administrador**: el motor solo toca ajustes y archivos del usuario
  y se niega a trabajar elevado. Evita la escalada por junctions que sufrió BleachBit
  (CVE-2026-55567) y no hace falta un proceso auxiliar con privilegios.
- **Limpieza por elementos completos**: una carpeta de temporales se borra entera o no se
  toca, según su contenido más reciente.
- **GPU integrada o dedicada**: las marcas de D3DKMT solo existen en equipos híbridos, así
  que en el resto decide DXCore. Se carga al usarlo porque falta antes de Windows 10 2004.
- **Velocidad de la RAM**: si el valor puede ser el reloj (la mitad de la velocidad), no se
  muestra. Un aviso falso manda al usuario a tocar la BIOS sin motivo.
- **"Contenido sugerido" de Windows descartado**: no hay documentación de Microsoft.
- **Sesión de juego**: vigila el proceso en vez de lanzar el juego, para no aceptar rutas
  ni comandos.
- **Actualizaciones**: solo llegan las versiones publicadas en GitHub, nunca cada push. Se
  descargan en segundo plano y se instalan al cerrar la ventana, para no interrumpir. Con
  dos ventanas abiertas espera, porque el instalador cerraría la otra sin restaurar juegos.
- **Licencias de Tauri**: algunas dependencias son MPL-2.0. Se usan sin modificar y cada
  paquete incluye los avisos de terceros.

## Verificado en Windows 11 (compilación 26300)

- Pruebas, clippy, formato y `cargo deny check`.
- Compila con Rust 1.95, el mínimo declarado.
- Tamaños de limpieza contrastados con los reales.
- La aplicación de escritorio muestra datos reales y termina al cerrar la ventana.
- Interfaz recorrida en la aplicación real: estados de los botones, foco, idiomas, modo sin transparencia y ventana mínima.
- El vidrio no se redibuja mientras solo cambian los datos.
- Memoria con la interfaz: 116 MiB. No cumple el objetivo de 100 MB.
- Instalador: instalar, actualizar encima, desinstalar y volver a instalar.
- Actualización de una versión de prueba a otra desde un servidor local: al cerrar, con el
  botón, con el ajuste desactivado y con dos ventanas. Rechaza un archivo alterado y una
  versión distinta de la firmada.
- Lecturas contrastadas con WMI y `nvidia-smi`.
- Consumo propio: [BENCHMARKS.md](BENCHMARKS.md).

## No verificado

- Aplicar optimizaciones sobre los ajustes reales. Las pruebas usan memoria, una clave
  temporal del registro y directorios temporales.
- Linux en un equipo real, y Windows 10.
- El flujo de publicación, nunca ejecutado en GitHub, y la actualización desde GitHub.
- La actualización del AppImage en Linux.
- Una vez, con dos ventanas, la actualización quedó para la siguiente apertura. No se repitió
  en siete intentos.

## Pendiente

1. Probar en Windows 10 y en un Linux con hardware real.
2. Confirmar el titular del copyright y el identificador
   `io.github.zizarps.vitrale` de `apps/desktop/tauri.conf.json`.
3. Diseño: el logo y el icono son un dibujo propio. Si se quiere usar, falta la imagen de fondo de Figma con
   su licencia. Ahora el fondo es un dibujo propio del shader.
4. Activar "Private vulnerability reporting" en GitHub; `SECURITY.md` depende de ello.
5. Firmar los instaladores de Windows, si hay certificado.
