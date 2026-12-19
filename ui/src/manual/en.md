Voltaris is a program for designing and calculating power supply systems. You draw a schematic of blocks: sources, converters, loads, protection, cables and connection points. The program calculates voltages, currents, losses and efficiency, checks limits, runs transients and sweeps variants.

A schematic in Voltaris is not a pile of transistors but a block diagram with electrical meaning: every block stands for a whole device (a battery, a converter, a load, a fuse) with its ports, parameters and model. This shows the whole power path - from the source to every load - not one converter.

## 1. Basic concepts

- **Block** - an element of the schematic: a source, converter, load, cable, protection, custom model or junction. A block has a name, parameters, ports and a switch.
- **Port** - a connection point on a block. An input port (`IN`) takes energy, an output port (`OUT`) gives it.
- **Wire** - a connection from an output port of one block to an input port of another.
- **Net** - all the wires and ports that are connected to each other directly.
- **Junction** - a point where several wires merge into one net; it lets a wire branch off another wire.
- **Group** - several blocks joined together.
- **Clone** - a copy of a group tied to the original: a change inside one clone happens in all of them, but wires and the calculation are their own.
- **Scenario** - a set of conditions: which parameter values to take (minimum, nominal, maximum), which blocks to switch on, which load profiles to apply.
- **Load profile** - how the power or current of a load changes over time.
- **Sweep** - calculating many variants over a grid of parameter values.
- **Widget** - a chart, table, text note or page placed right on the schematic.
- **Variable** - a named number or formula of the project that formulas and texts can use.
- **Operating point** - the result of the calculation at the given parameters: voltages, currents, powers, losses and efficiency of every block and of the whole system.

## 2. First project: from an empty schematic to a report

1. Start Voltaris and click **New** (or Ctrl+N). A project is one file with the extension `.voltaris`.
2. In the left panel open the **Library** tab. In the sources category find **Voltage source** and click it - the block appears on the schematic. The same component can be dragged with the mouse where you want it.
3. Add a converter the same way (for example, **DC-DC buck 5 V (generic)**) and a load (**Constant-power load**).
4. Connect the blocks: drag from the `out` port of the source to the `in` port of the converter, then from the `out` of the converter to the `in` of the load.
5. Click the source and in the **Properties** on the right set the voltage, for example `12` (volts).
6. For the converter set the output voltage `5` and the efficiency `0.9`. For the load - the power `1`.
7. Press **F5** (or the **Calculate** button). The coloured badges on the blocks and the status bar show the result: about 5 V and 0.2 A at the converter output, about 0.093 A at its input at 12 V.
8. Save the project: Ctrl+S, then choose a folder and a file name.

Now let us make the project more like one for a real board.

9. **Name the blocks.** Select the source and rename it to `VBat` in the properties, the converter to `Buck5V`, the load to `Sensor`. The names go into formulas and reports.
10. **Make a second source.** Add another **Voltage source**, call it `VBat2`, set it to 12 V too, and give both sources a resistance of `0.1` ohm.
11. **Join the sources through diodes.** Add two **OR-ing diode** blocks and connect: `VBat` → diode 1 → the `Buck5V` input, `VBat2` → diode 2 → the same input. Now the sources share the load, and the diodes keep one from charging the other.
12. **Add a cable.** Put a **Cable** between the `Buck5V` output and `Sensor`, and set its resistance to `0.05` ohm.
13. **Set limits.** For `Buck5V` in the limits section set, for example, the output current `1` A and the loss `2` W; for `Sensor` - the minimum input voltage `4.5` V. Diagnostics now warns about an overload.
14. **Set ranges.** For `VBat` click `↔` by the voltage and enter 10…14 V; for `Sensor` - power 0.5…1.5 W. Scenarios and sweeps will use these ranges.
15. **Create scenarios.** On the **Scenarios** tab click **Standard set** - "Low input", "High input", "Maximum load" and "Worst case" appear. Pick a scenario, click **Use for calculations** and press F5 again.
16. **Compare scenarios.** Click **Compare all** and see where loads, losses and warnings are worse.
17. **Run a sweep.** On the **Sweeps** tab add an axis: `VBat`, voltage, from 10 to 14 with step 1. Run it - you get a table of efficiency and losses for every input voltage.
18. **Add a load profile.** On the **Profiles** tab create a profile for `Sensor`, for example a periodic one: period 10 s, duty 50 %, high level 1.5 W, low level 0.3 W. Assign it to the load in its properties.
19. **Run the timeline.** On the **Timeline** tab set the length and click **Run timeline**: you see charts and the energy of the run.
20. **Check the turn-on.** Set the `Buck5V` output capacitance to `100u`, the load capacitance to `10u`, and run the **Transient** with "Start from zero". The peak current shows whether the cable survives the inrush.
21. **Make a report.** Add a **Table** (the results of the active scenario), a **Text** with your conclusions and a **Page** around the part you need, then click **Export** and save the page as PNG.
22. Save the project once more.

What you should get: a schematic with two redundant sources, a converter, a cable and a load; a calculated operating point; scenarios that show the worst case; a sweep that shows the margin on the input voltage; a profile and a timeline; a transient with the inrush current; and a report with a page ready to export. At every step look at **Diagnostics**: it tells you what is wrong.

## 3. The program window

- **Top bar** - files (new, open, save, save as), export, undo and redo, calculation, schematic tools (align, groups, chart, table, text, page), and on the right the bug report, settings, help and support.
- **Left panel** - two tabs: **Project** (the schematic as a tree) and **Library** (the component catalogue). Ctrl+B folds it away.
- **Centre** - the tabs **Schematic**, **Profiles**, **Timeline**, **Transient**, **Scenarios**, **Sweeps**, **SPICE** (netlist), **Diagnostics**. Tabs can be dragged, the area split and their order changed; the layout is remembered on this computer.
- **Properties (Inspector)** on the right - the parameters of the selected block, chart, table, text or page. With nothing selected it shows the project variables.
- **Status bar** at the bottom - errors and warnings, power of the sources, power of the loads, losses, efficiency and whether an AI agent is connected.
- **Minimap** in the corner of the schematic helps in a big project; it can be switched off in the settings.

The sizes of the panels change by dragging the separators. The layout can be reset in the settings.

## 4. Component library

The library is a catalogue of ready blocks. Components are ideal by default: no parasitic resistance, 100 % efficiency and no limits; set the real values and ratings in the properties. Components are grouped by category: **Sources**, **Converters**, **Loads**, **Passive**, and also **This project** and **Custom** (your own).

- Type part of a name in the search field - the list is filtered.
- Click a component: it is added to the schematic next to the selected block and, if something is selected, wired to it.
- Drag a component with the mouse - it lands where you release the button.
- **Ctrl+K** opens quick add: start typing a name, choose with the arrow keys and press Enter. It is faster than searching the panel.
- A block of yours can be saved as a component: select it, open the component section in the properties and click **Save as component…**, give it a name and a category. It appears in the project library.

## 5. Blocks and their parameters

The parameters of a block are edited in **Properties**. A value can be a number with a prefix and a unit (`4.7k`, `100m`, `2.5u`, `12V`, `500mA`) or a formula that starts with `=`.

- **Source** - an ideal voltage source with an internal resistance. Parameters: voltage (`voltage`, V) and resistance (`resistance`, ohm). Zero resistance is an ideal source; with several parallel sources set a resistance, or the current will not be shared between them.
- **Converter** - a regulated output. Parameters: output voltage (`vout`, V), efficiency (`efficiency`, 0…1), output resistance or droop (`rout`, ohm), input and output capacitance (`cin`, `cout`, F). `rout` lets parallel converters share the load instead of fighting each other. `cin` and `cout` matter only in a transient.
- **Load** - draws power, current or behaves as a resistance; the three add up and the unused ones are zero. The **Count** parameter (`count`) puts several identical loads in parallel: parameters and limits are for one load, and the result is their sum. The count is a whole number of at least 1. There is also a capacitance (`capacitance`, F) and its ESR (`esr`, ohm) - for a transient.
- **Cable** - resistance (`resistance`, ohm) and inductance (`inductance`, H). The resistance can be computed from the size: shape, length, material and temperature.
- **Connector** - several independent contacts (pins) in one block. Every pin has its own IN/OUT pair, contact resistance and current rating; the loss is the sum over the pins. The pin count is changed in the properties, and the ports on the schematic follow it; the block grows by whole grid cells, and the wires of removed pins are removed (undo brings them back). A pin over its current rating is reported with its number.
- **OR-ing diode** - a diode for joining sources: forward voltage (`vf`, V at 1 A) and resistance (`ron`, ohm). The diode section takes points from the datasheet (current and voltage); an exponential curve is fitted to them, and `vf` is used when there are none.
- **Hot-swap** - a series switch with protection. Parameters: resistance (`ron`), current limit (`ilimit`, A), turn-on time (`ramp`, s) and the input undervoltage threshold (`uvlo`, V). `ilimit` is a ceiling, not a setpoint: below it the switch is just `ron`, at it the current is held (for instance while charging the capacitance downstream, which is what it is for). It is part of the model, so it changes the calculation - unlike the limits of the block, which are only checked afterwards. A steady load that needs more than `ilimit` leaves the switch holding the current while the voltage behind it collapses.
- **Junction** - it has no parameters: input and output are one net.
- **Custom** - behaviour that you describe with formulas for the currents at the ports.

**Efficiency curves.** A converter has an **Efficiency curves** section in its properties. While there are no curves, the constant `efficiency` is used; when curves exist, that parameter is marked "unused". The **Create a curve** button adds a starter curve for 12 V from the current efficiency and the maximum output current. In the plot a point can be dragged, a click on the field adds a point, a right click (or Delete) removes it; the table under the plot sets values exactly. Points must go in increasing current, and the efficiency must be above 0 and at most 100 %. Curves for different input voltages are added as text (open "Edit as text"): one line per voltage, `12: 0.01=0.62, 0.1=0.85, 1=0.92` - that is 12 V with "current=efficiency" pairs. With several curves, tabs by input voltage appear above the plot.

**Cable size.** A cable has a **Size** section in its properties. Tick "Resistance from size" and set the shape (round wire with a diameter, rectangular bar with width and thickness, or a given cross-section in mm²), the length in metres, the material and the temperature. The resistance is computed as ρ(T) · length / area and appears in the `resistance` parameter; it cannot be typed in by hand then. If the resistance is already a formula, remove the formula first. For the "Other" material you can enter your own resistivity and temperature coefficient.

Every block has a power button (⏻). A switched-off block takes no part in the calculation and is marked **OFF**. If a block is on but no energy reaches it (something before it is off), it shows **No power** and is left out too.

## 6. Connections and wires

- A wire goes only from `OUT` to `IN`. A block cannot be wired to itself, and two wires cannot run between the same ports.
- Drag from port to port with the mouse. While dragging, the picked port is highlighted in one color and the port under the pointer in another. Wires can be moved and deleted by selecting them and pressing Del.
- Wires of different nets that cross simply cross - there is no connection. A connection is made with a **Junction** dot: it merges several wires into one net.
- One output can feed many inputs, and several wires can meet at one input. A **Junction** dot is for branching a wire off another wire instead of pulling a second wire from the same port.
- The look of the schematic (thickness, dashes, corners, wire "hops") is changed in the settings on the **Schematic** tab.

## 7. Working with the schematic

- **Selection**: click a block, drag a rectangle with the left button around several blocks, or press Ctrl+A.
- **Moving**: drag blocks; the grid keeps them aligned. **Align** in the top bar snaps the selected blocks to the grid.
- **Zoom and pan**: the mouse wheel zooms; the middle or right button (or Space + drag) moves over the schematic.
- **Copying**: Ctrl+C and Ctrl+V, duplicate - Ctrl+D, delete - Del.
- **Undo and redo**: Ctrl+Z and Ctrl+Y (or Ctrl+Shift+Z).
- **Block names** are changed in the properties. A name is trimmed, cannot be empty, longer than 100 characters, contain control characters or equal the name of another block. It is used in formulas and texts, so give blocks meaningful names: `VBat`, `Buck5V`, `Sensor`.
- **Groups**: select blocks and click **Group** (Ctrl+G). **Clone group** (Ctrl+Shift+D) makes a tied copy. **Ungroup** (Ctrl+Shift+G) takes the group apart. A group tag can be renamed by double-click; a group name is up to 100 characters. Drag the tag to move the whole group.

## 8. Parameters, formulas, ranges and variables

**Units and entering values.** A number can be written with an SI prefix: `p` (10⁻¹²), `n`, `u` or `µ`, `m`, `k`, `M`, `G`, and with the unit of the field: `4.7k`, `100m`, `2.5u`, `12V`, `500mA`. Without a unit the number is taken in the unit of the field. `%` means hundredths: `90%` is `0.9`. Separate the fractional part with a dot. Negative numbers are allowed only where they make sense (a voltage, for example); power, resistance and capacitance are not.

**Parameter formulas.** Start with `=`, for example `= voltage * 2` or `= min(5, vbat)`. Supported: numbers, the operators `+ - * / **`, comparisons `< <= > >= == !=` (giving 1 or 0), the conditional `a ? b : c`, the functions `min max abs sqrt exp ln pow`, variable names and references to parameters of other blocks: `Buck.vout`, and for names with spaces `"Buck 5V".vout`. There are no loops or assignments: a formula always finishes.

**Ranges.** The `↔` button next to a parameter sets a minimum and a maximum. Scenarios and sweeps take their extreme values from it.

**Variables.** With nothing selected, the properties show the project variables. A variable is a name and a number (with a unit). Its value is a number or a formula over other variables: `rlim = 15`, `cur_lim = rlim * 10 / 1000.5`; variable formulas are evaluated before the blocks, and the order of the rows does not matter. It can be used in parameter formulas, limits and texts. Its computed value is shown under the formula and in the project tree, and renaming a variable updates the references to it. Names should be meaningful: `vbat`, `ambient`, `k_derate`.

**References in texts.** In text notes and captions, braces insert a value: `{name}` - a variable, `{Block.param}` - a parameter of a block, `{Block#p_loss}` - a calculation result, `{system#p_loads}` - a system total. If the name has spaces, put it in quotes.

## 9. Calculation and results

- **F5** or the **Calculate** button finds the operating point.
- With **automatic calculation** on (in the settings), the schematic is recalculated after every change a moment later. Otherwise a result goes stale after an edit until you recalculate; stale numbers are shown dimmed.
- The **calculation engine** is chosen in the settings: the Voltaris solver (fast) or ngspice (an outside program). A result remembers the engine that made it. The same place compares the two engines on the current project.
- The **block properties** show its voltages, currents, powers, losses and efficiency.
- The **status bar** shows the totals: power from the sources, power to the loads, losses and the overall efficiency.
- The **project tree** on the left shows the same values next to block names and highlights blocks with problems.
- Results can be shown on the schematic: add a **Chart**, a **Table** or a text note from the top bar.

## 10. Diagnostics, limits and findings

The **Diagnostics** tab collects everything the calculation found:

- **Errors** - the calculation is impossible or wrong: no source, an input not connected, a bad formula, the engine unavailable.
- **Warnings** - the calculation is possible but the result is suspicious: an ideal source in parallel with others, a single efficiency curve, efficiency outside the data range, a load not getting the power it asks for, ngspice not found.
- **Findings** - weak places of the project: a limit exceeded, a parameter close to its limit, low efficiency, one block causing most of the losses, a single point of failure that cuts power from loads.

**Limits** are set in the block properties, in the limits section. They are maximum currents and powers, minimum and maximum voltages - the analysis checks them and raises a finding when one is exceeded. An empty field means "no limit". A limit never changes the calculation itself: it is only checked afterwards. A field takes a number or a formula over variables and block parameters: `= cur_lim * 0.9`. Each kind of block has its own set. Protection coordination is checked too: the fuses below are summed as power with the branch voltage and the efficiency of the converters on the way; when that comes to more than an upstream fuse, a finding says it may open before them at full load:

- **Source** - output current, output power.
- **Converter** - input and output current, input and output power, loss, minimum and maximum input voltage.
- **Load** - minimum and maximum input voltage, input current.
- **Cable** - input current, loss, maximum input voltage.
- **Connector** - total input current, loss.
- **OR-ing diode** - input current, loss.
- **Hot-swap** - input current, loss, maximum input voltage.
- **Custom** - all currents and powers, loss, minimum and maximum input voltage.
- **Junction** - no limits.

**Reliability.** The Diagnostics panel shows, next to the problems, the minimal cut sets of several blocks - the sets of blocks whose failure together leaves a load without power - and the fault consequences that add something new: lost loads or new limit violations. A set of one block is already listed above as a single point of failure and is not repeated here. Faults are recalculated with the scheme: automatically after edits or with the Calculate button, depending on the automatic-calculation setting. On a short (in a load or a series element), a fuse whose input current limit is exceeded counts as opened: the furthest downstream one opens first, then the scheme is recalculated and the upstream ones are checked again. The report shows which fuses opened and which other loads lost power. The report is a table: the fault, the fuses that opened, the loads without power, the new limit violations and whether the calculation converged. This is a simplified model: time-current curves and selectivity are not considered.

## 11. Scenarios

A scenario is a variant of the conditions of the calculation. It is needed when parameters have a `↔` range.

- Add scenarios on the **Scenarios** tab.
- For every parameter with a range choose **Min**, **Nom** or **Max**.
- The **Standard set** makes typical scenarios from the ranges: low input, high input, maximum load and the worst case.
- A scenario can switch individual blocks on or off and give loads other profiles.
- **Use for calculations** makes the scenario active: the schematic and the tables are calculated by it.
- **Compare all** runs the scenarios and compares loads, losses, errors and warnings.

Scenarios do not change the project - they change how it is calculated.

## 12. Sweeps

A sweep is a calculation over a grid of values, when you want to see a dependence, not one variant.

- On the **Sweeps** tab add an axis: a block and its parameter, or a project variable, from, to, step.
- Several axes give a multidimensional grid.
- One sweep can run at most 10 000 cases.
- Run the sweep: every case is calculated separately, in its own process, so one failure does not stop the rest.
- The results show the state, the errors and the totals of every case; failed attempts are retried.
- A sweep can be cancelled and its result deleted. If the schematic changed after the run, the result is marked stale.

Sweeps are good for checking margins: how efficiency or losses change with input voltage, capacitance, cable resistance.

## 13. Load profiles and the timeline

A **profile** describes how a load changes over time. On the **Profiles** tab create a profile and choose its shape:

- **Constant** - one value.
- **Table** - "time - value" points; interpolation is linear or stepped.
- **Periodic** - period, duty, high and low levels, delay.
- **States** - named levels and a sequence of states.

A profile sets power or current. Assign a profile to a load in its properties (the profile section) - then in a transient and in the timeline the load follows it.

The **timeline** calculates the schematic at every instant of the profiles and shows charts of voltage, current and power, the energy of the run, the energy taken and lost, and peak values. Instants that did not finish are listed and left out.

## 14. Transient

The **Transient** tab simulates the schematic in time with capacitances, inductances and switching. The parameters that matter here are `cin`, `cout`, `capacitance`, `esr`, `inductance`, `ramp` and `ilimit`.

- Set the simulation time and the step (at most 5000 points).
- **Start from zero** switches the sources on at time zero and treats capacitors and inductors as empty - so the inrush current is visible.
- The source rise time sets how smoothly they turn on.
- Loads can follow their profiles.
- The result shows voltages (start, end, minimum, drop, overshoot, settling time) and currents (peak, time of the peak, end, peak ratio) - handy for inrush and capacitor margin.

The transient is calculated in ngspice; if it is not installed, the tab says so.

## 15. Widgets on the schematic and export

From the top bar you can add to the schematic:

- **Chart** - shows the curves of the last timeline or transient run. A chart has one axis, so all its curves share one unit. The curves are chosen in the chart properties.
- **Table** - rows and columns with the results of the last quick calculation of the active scenario: blocks or system totals, configurable columns (voltages, currents, powers, losses, efficiency).
- **Text** - a note with Markdown (headings, bold, italic, code, lists) and references to values.
- **Page** - a frame of a report page. Everything inside is dragged together with it by its title.

**Export** saves the schematic or one page as PNG or SVG. You can choose the whole schematic or a particular page, and the PNG sharpness from 1 to 8. A too big schematic (more than 400 blocks) cannot be exported whole - make the area smaller or split it into pages.

## 16. Groups and clones

A group joins blocks so they can be worked with together. A clone is a copy of the group tied to the original:

- Changes inside one clone (renaming, parameters, adding or deleting a block) happen in all clones.
- Wires, connections and the calculation are each clone's own.
- This is handy for repeated parts: several identical power channels, backup branches, blocks with the same load.

## 17. Files, examples and bug reports

- A project is one `.voltaris` file (the RON format with a version number). A file newer than the program understands does not open - you get an error about the format version.
- **New**, **Open…**, **Save**, **Save as…** are in the top bar and on Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S.
- When a window with unsaved changes is closed, the program asks whether to save them.
- The folder `examples/` has ready projects: a rover, a redundant node, a server rack, a multichannel system and big grids for performance checks. They are good to open and take apart to see what a good project looks like.
- The **bug report** button saves a copy of the project, the last lines of the interface log and a screenshot into the folder `bugs/` next to the program. Nothing is sent anywhere: attach the files to a message yourself.

## 18. Settings

Opened by the gear button:

- **Language** - English, Russian or Esperanto. It changes at once and is remembered on this computer.
- **Theme** - from light to high contrast.
- **Engine** - the Voltaris solver or ngspice; the same place compares the two engines.
- **Automatic calculation** - recalculate after every change.
- **Minimap** - show the map of the schematic in the corner.
- **Schematic** - colours, grid (shown or not, its pattern and colour; the step is fixed), wires, ports and block shape of the drawing.
- **MCP** - the local server for an AI agent.
- **Reset layout** - put the panels back to their default sizes.

Settings are kept on the computer, not in the project.

## 19. AI agent (MCP)

In the settings, on the **MCP** tab, Voltaris can start a local MCP server through which an AI agent edits and calculates the open project with tools. The agent sees the same state as the window: every change is visible and can be undone.

- **Enabled** starts the server.
- **Port** - from 1024 to 65535.
- **Permissions**: "Read only" - the agent sees the project and the last results but changes nothing. "Read and calculate" - it can also calculate and run sweeps, the project does not change. "Read, calculate and edit" - it can add and delete blocks, change parameters, open and save files in the project folder.
- **Folder** limits where the agent may open and save projects.
- **Token** - the secret the agent must send: whoever has it can use the server while it runs.
- The indicator in the status bar is highlighted while an agent is connected.

**How to connect an agent.** Enable the server, choose the permissions and the folder. The MCP section shows a ready connection command (for Claude Code) - copy it with the button and run it in a terminal or add it to the agent's settings. The command contains the token, so do not publish it. Until an agent connects, the state is "on, waiting for an agent"; after it connects, the indicator in the status bar lights up. The token can be hidden, shown or replaced with a new one - a new token stops the old one.

## 20. Custom block

A custom block is for when the ready models are not enough: you describe its behaviour with formulas for the currents at the ports. Open the block properties and the model section - the model text is edited there.

The syntax is one statement per line:

- `param name = value` - a parameter, it appears in the block properties;
- `let name = formula` - an intermediate value;
- `current port = formula` - the current at a port (for example, `current in = ...` and `current out = ...`);
- `table name` - a table function with `x:`, `y:` and `z:` lines.

A simple example - a 5 V source with an output resistance of 0.05 ohm:

- `param vout = 5`
- `param rout = 0.05`
- `current out = (V_out - vout) / rout`
- `current in = -(V_out - vout) / rout`

When the output sags below `vout`, the current at the output port is negative (the block delivers energy) and at the input port positive (the block takes it).

A table defines a function of one or two arguments:

- `table eta`
- `x: 0 0.5 1`
- `y: 12 24`
- `z: 0.8 0.9 0.92`
- `z: 0.82 0.93 0.95`

Here `eta(0.5, 12)` is 0.9 and `eta(0.5, 24)` is 0.93. Without a `y:` line the table takes one argument: `eta(x)`.

Formulas can use the port voltages `V_in` and `V_out`. Comments start with `#`. The current flowing from the net into the block is positive; an output port that delivers current gives a negative number. Formulas are checked: if there is an error, its text appears under the field.

## 21. Keyboard and mouse

- The mouse wheel zooms the schematic; the middle or right button, or Space with dragging, pans it.
- The left button on empty space draws a selection rectangle.
- Del deletes the selection; Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+D copy, cut, paste, duplicate.
- Ctrl+Z, Ctrl+Y undo and redo.
- F5 calculates; F1 opens this help.
- Ctrl+K adds a component quickly.

The exact key combinations are in the table at the end of the help.

## 22. A checklist for a good project

- **One block, one function.** Do not mix a converter and protection in one block if they can be separate.
- **Meaningful names.** `VBat`, `Buck5V`, `CanBus`, not `Block 7`. Names go into formulas and reports.
- **Real ranges.** Set `↔` for the input voltage, the load, resistance and capacitance tolerances - then scenarios and sweeps show the real margin.
- **Limits.** Enter the maximum currents and voltages from the component datasheets - diagnostics warns about an overload in advance.
- **Do not idealize the sources.** The internal resistance of a source and the `rout` of a converter make the current sharing realistic.
- **Efficiency curves.** If the converter has datasheet curves, replace the constant efficiency with them - the result under different loads becomes more honest.
- **Check the extremes.** The scenarios "low input", "high input", "maximum load" and "worst case" are the minimum for any project.
- **Read the diagnostics.** Fix errors, check warnings, and for limit findings decide whether it is a margin or an overload.
- **Check the transients.** The inrush current and the sag at turn-on are often more important than the operating point; set the capacitances and inductances and run a transient.
- **Compare the engines.** If a result looks suspicious, run the project in both engines and look at the differences.
- **Keep the stages.** Versions of the project in separate files help you return to a working state.
- **Make the report.** Lay the blocks out on pages, add text notes with the calculations and export the pages as PNG or SVG.

## 23. Common problems

- **A block is marked "No power".** A block before it is off, or there is no wire from a source. Switch the chain on or check the connections.
- **A block is "OFF".** Press its power button or switch it on in the properties.
- **The numbers are stale.** The schematic changed after the calculation - press F5 or turn on automatic calculation.
- **"Ideal source in parallel with others".** Set the internal resistance of the sources.
- **The load does not get its power.** The source or converter cannot deliver what is asked; check the limits, resistances and currents.
- **The transient is empty or warns.** It needs capacitances and inductances, ngspice installed and a sane time and step.
- **No chart.** First run a timeline or a transient; a chart shows their curves.
- **A format version error.** The file was saved by a newer Voltaris - open it there.
- **A formula is not accepted.** Check the variable names, brackets and block references; the message under the field says what is wrong.
- **The MCP port is busy.** Choose another port or close the program that uses it.
- **The agent does not connect.** Check that the server is on, the token matches, the folder exists and the permissions are enough.
