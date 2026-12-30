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
| Integrated or discrete GPU | Yes, from Windows 10 2004. Before, hybrid machines only | No |
| Monitors and refresh rate | Yes | No |
| Memory speed | Yes, when the firmware reports it | Administrator only |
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

**NVIDIA sensors** are off by default because polling them can keep the discrete GPU of a laptop awake. Enable them with `vitrale config set monitoring.nvidia_sensors true`.

**Memory speed** compares the speed in use with the one the firmware declares, or the one in the part number of G.Skill, Corsair and Kingston modules when it is higher. With XMP or EXPO off, many boards only declare the base speed, so modules of other makers can go unnoticed.

**Monitor connected to the motherboard** is only reported on computers without a battery or a built-in screen, when every monitor is on the integrated GPU and there is a discrete one. It was tested with prepared data, not on a real desktop computer.

**Processor load** follows the share of time in use. The Windows 11 Task Manager can show a higher figure because it also accounts for turbo frequency.
