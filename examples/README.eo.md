# Ekzemplaj projektoj

[English](README.md) · [Русский](README.ru.md) · **Esperanto**

Malfermu dosieron per **Dosiero → Malfermi** en Voltaris. Ĉiuj dosieroj estas RON-projektoj (`format_version: 2`).

## `rover.voltaris` — Nutra arbo de esplorveturilo (malgranda)

Kompakta ekde-fino ekzemplo de nutra sistemo por esplorveturilo.

- **Grandeco:** 9 blokoj, 8 dratoj.
- **Topologio:** 4S-bateria fonto, ĉefa kablo, hot-swap, 5 V malaltiga konvertilo, 3.3 V LDO, kaj ŝarĝoj (MCU, motoroj, sensiloj, LED-strio).
- **Variabloj:** `vbat`, `motor_power` (uzataj por parametrigi la modelon).
- **Profiloj:** dormo/aktiveco de MCU, motora funkciado, malalta baterio, profildatenoj por plej malbona kazo.
- **Scenaro:** `High load`.
- **Taŭga por:** unua lanĉo, kontrolo de funkcipunkto, ŝanĝo de scenaroj kaj eksperimentado kun parametroj sur malgranda skemo.

## `multichannel.voltaris` — Redunda multkanala nodo (meza)

Pli realisma tabulnivela nutra arbo kun redundo kaj miksitaj ŝarĝoj.

- **Grandeco:** 38 blokoj, 39 dratoj.
- **Topologio:** 12 V bateria enigo kaj 24 V busa enigo, izolita 24→12 konvertilo, 5 V buck-reloj, 3.3 V LDO-oj, dioda OR-ing, hot-swap-blokoj, kabloj kaj pluraj ŝarĝoj (komputa modulo, MCU, sensiloj, analoga fronto, radio-PA, hejtilo, aktuatoroj).
- **Variabloj:** `p_heater`, `p_pa`, `v_bus`.
- **Profiloj:** radio idle/RX/TX, dormo/aktiveco de MCU, komputa eksplodo, movo de aktuatoroj, hejtila termostato, busaj malaltiĝoj / low-bus kazoj.
- **Scenaro:** `Full load, TX`.
- **Taŭga por:** kontroli redundon/OR-ing, kazojn de fontoperdo kaj efikon de ŝarg-profiloj al la nutra arbo.

## `ocp-tioga-pass.voltaris` — OCP Tioga Pass 2-inginga servila tabulo (realisma)

Realisma ekzemplo de serviltabula nutro-distribuo en stilo OCP Tioga Pass (2 ingoj).

- **Grandeco:** 41 blokoj, 40 dratoj.
- **Topologio:** 12 V enigo, hot-swap/kurentlimaj stadioj, pluraj buck-konvertiloj (inkluzive VR-stadiojn), kabloj/izolaj elementoj kaj multaj ŝarĝoj (CPU-oj, DIMM-grupoj, PCH, NIC, diskoj/PCIe, ventoliloj, BMC/standby-reloj).
- **Variabloj:** `cpu_power`, `dimm_power`, `hdd_count`, `v_bus`.
- **Profiloj:** potencostatoj de CPU/NIC/uncore/PCIe/ventoliloj/diskoj/DIMM, ankaŭ idle/high-input/low-input/worst-case profiloj.
- **Scenaro:** `High power, stock board (trips)`.
- **Taŭga por:** analizo de realisma multrela servila nutra arbo, lim-kontroloj kaj komparo de funkciaj reĝimoj.

## `server-hall.voltaris` — 48 V servila halo (strestesto)

Granda generita modelo de nutro-distribuo por rendimento/strestestado.

- **Grandeco:** 1000 blokoj, 999 dratoj.
- **Topologio:** 48 V eniroj (A/B) plus UPS-baterio, OR-ing, backbone/busbaroj, multaj rako-branĉoj kaj kabloj, konvertiloj kaj granda nombro da ŝarĝoj (CPU/tabuloj/SSD/ventoliloj/ŝaltiloj/lumigado/BMS ktp.).
- **Variabloj:** `fan_duty`, `p_board`, `p_cpu`, `p_fan`, `p_ssd`, `p_switch`, `r_rack`, `v_bus`, `v_ups`.
- **Profiloj:** nokta idle, falo/brownout de Feed A, batch queue, web traffic, ventolila rampo.
- **Scenaro:** `Peak compute`.
- **Taŭga por:** UI/skema rendimento, solvila strestestado kaj laboro kun grandaj projektoj.
