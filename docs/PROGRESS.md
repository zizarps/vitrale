# Progreso

Actualizado: 2026-12-29. Leer esto primero al retomar el proyecto.

## Estado

| Fase | Estado |
| --- | --- |
| 0. Planificación | Hecha |
| 1. Fundaciones | Hecha. El CI está escrito, pero nunca se ha ejecutado en GitHub |
| 2. Información y monitorización | Hecha en Windows 11; Linux sin ejecutar |
| 3 a 8 | Sin empezar |

Nada modifica el sistema todavía: todas las funciones son de solo lectura,
salvo `config set`, que escribe el archivo de configuración propio.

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
- **Limpiador (fase 4)**: BleachBit tuvo una escalada de privilegios por junctions
  (CVE-2026-55567). Hay que borrar por handle, sin seguir enlaces, y sin elevar.

## Verificado en Windows 11 (compilación 26300)

- Pruebas, clippy, formato y `cargo deny check`.
- Compila con Rust 1.95, el mínimo declarado.
- Lecturas contrastadas con WMI y `nvidia-smi`.
- Consumo propio: [BENCHMARKS.md](BENCHMARKS.md).

## Pendiente

1. Primer push y primera ejecución del CI. El trabajo de Ubuntu será la primera vez que el programa se ejecute en Linux.
2. Probar en Windows 10 y en un Linux con hardware real.
3. Confirmar el nombre del proyecto y el titular del copyright en `LICENSE`.
4. Localizar el repositorio o la rama del colaborador de diseño.
5. Activar "Private vulnerability reporting" en GitHub; `SECURITY.md` depende de ello.
6. Medir una ventana vacía de Tauri 2 antes de comprometer el objetivo de 100 MB.
7. Fase 3: motor de optimizaciones. Requisitos en [OPTIMIZATIONS.md](OPTIMIZATIONS.md) y [SECURITY_MODEL.md](SECURITY_MODEL.md).
