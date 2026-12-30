# Compatibility

"Tested" means the program ran there and its values were compared with the system tools.

| System | State |
| --- | --- |
| Windows 11 x86_64 | Tested on build 26300, one hybrid Intel + NVIDIA laptop |
| Windows 10 x86_64 | Not tested |
| Windows ARM64 | Not compiled |
| Linux x86_64 | Compiles. Parsers tested with fixtures. **Never run on a real system** |

## Readings

| Reading | Windows | Linux |
| --- | --- | --- |
| Processor, memory, disks, network, processes | Yes | Yes |
| GPU load and memory | Any adapter with a WDDM 2 driver | amdgpu only |
| Integrated or discrete GPU | Hybrid machines only | No |
| Processor temperature | No | hwmon |
| Fans | NVIDIA cards that report them | hwmon |
| Power draw | NVIDIA | hwmon |
| Battery | Yes | Yes |

## Changes

| Function | Windows | Linux |
| --- | --- | --- |
| Preview, startup list, applications | Tested | Compiles; parsers tested |
| Apply and restore | Tested with memory and a temporary registry key. Not applied to the real settings | Tested with memory and simulated tools |
| Cleaning | Tested on temporary directories. Sizes compared with the real ones | Same tests, not run on Linux |
| Startup folder, scheduled tasks, services | No | Not applicable |

**Processor temperature on Windows** needs a kernel driver. The ACPI thermal zone readable without one gave a constant 28 °C on the test laptop, so it is not presented as the processor temperature.

**NVIDIA sensors** are off by default because polling them can keep the discrete GPU of a laptop awake. Enable them with `optimizer config set monitoring.nvidia_sensors true`.

**Processor load** follows the share of time in use. The Windows 11 Task Manager can show a higher figure because it also accounts for turbo frequency.
