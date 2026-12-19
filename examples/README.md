# Example projects

**English** · [Русский](README.ru.md) · [Esperanto](README.eo.md)

Open a file with **File → Open** in Voltaris. All files are RON projects (`format_version: 2`).

## `rover.voltaris` — Rover power tree (small)

A compact end-to-end example for a rover power system.

- **Size:** 9 blocks, 8 wires.
- **Topology:** 4S battery source, main cable, hot-swap, 5 V buck converter, 3.3 V LDO, and loads (MCU, motors, sensors, LED strip).
- **Variables:** `vbat`, `motor_power` (used to parameterize the model).
- **Profiles:** MCU sleep/active, motor run, low battery, worst-case style profile data.
- **Scenario:** `High load`.
- **Good for:** first run, checking operating point, switching scenarios, and experimenting with parameter changes on a small schematic.

## `multichannel.voltaris` — Redundant multichannel node (medium)

A more realistic board-level power tree with redundancy and mixed loads.

- **Size:** 38 blocks, 39 wires.
- **Topology:** 12 V battery input and 24 V bus input, isolated 24→12 converter, 5 V buck rails, 3.3 V LDOs, diode ORing, hot-swap blocks, cables, and multiple loads (compute module, MCU, sensors, analog front-end, radio PA, heater, actuators).
- **Variables:** `p_heater`, `p_pa`, `v_bus`.
- **Profiles:** radio idle/RX/TX, MCU sleep/active, compute burst, actuator moves, heater thermostat, bus brownout / low-bus cases.
- **Scenario:** `Full load, TX`.
- **Good for:** checking redundancy/ORing behavior, source-loss cases, and how load profiles affect the power tree.

## `ocp-tioga-pass.voltaris` — OCP Tioga Pass 2-socket server board (realistic)

A realistic server-board power distribution example based on an OCP Tioga Pass style 2-socket design.

- **Size:** 41 blocks, 40 wires.
- **Topology:** 12 V input, hot-swap/current-limit stages, multiple buck converters (including VR stages), cables/isolation elements, and many loads (CPUs, DIMM groups, PCH, NIC, disks/PCIe, fans, BMC/standby rails).
- **Variables:** `cpu_power`, `dimm_power`, `hdd_count`, `v_bus`.
- **Profiles:** CPU/NIC/uncore/PCIe/fan/disk/DIMM power states, idle/high-input/low-input/worst-case related profiles.
- **Scenario:** `High power, stock board (trips)`.
- **Good for:** inspecting a real-world multi-rail server power tree, limit checks, and comparing operating modes.

## `server-hall.voltaris` — 48 V server hall (stress test)

A large generated power-distribution model intended for performance/stress testing.

- **Size:** 1000 blocks, 999 wires.
- **Topology:** 48 V feeds (A/B) plus UPS battery, ORing, backbone/busbars, many rack feed/cable branches, converters, and a large number of loads (CPU/board/SSD/fan/switch/lighting/BMS etc.).
- **Variables:** `fan_duty`, `p_board`, `p_cpu`, `p_fan`, `p_ssd`, `p_switch`, `r_rack`, `v_bus`, `v_ups`.
- **Profiles:** night idle, feed sag/brownout, batch queue, web traffic, fan ramp.
- **Scenario:** `Peak compute`.
- **Good for:** UI/schematic performance, solver stress testing, and working with large projects.
