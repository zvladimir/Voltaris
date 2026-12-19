Voltaris estas programo por projekti kaj kalkuli sistemojn de elektra nutrado. Vi desegnas skemon el blokoj: fontoj, konvertiloj, ŝarĝoj, protekto, kabloj kaj kunigaj punktoj. La programo kalkulas tensiojn, kurentojn, perdojn kaj efikecon, kontrolas limojn, rulas transirojn kaj trakuras variantojn.

Skemo en Voltaris ne estas aro da transistoj, sed bloka diagramo kun elektra signifo: ĉiu bloko prezentas tutan aparaton (akumulatoron, konvertilon, ŝarĝon, fandilon) kun siaj havenoj, parametroj kaj modelo. Tiel videblas la tuta energia vojo - de la fonto ĝis ĉiu ŝarĝo - ne unu konvertilo.

## 1. Bazaj konceptoj

- **Bloko** - elemento de la skemo: fonto, konvertilo, ŝarĝo, kablo, protekto, propra modelo aŭ kuniĝo. Bloko havas nomon, parametrojn, havenojn kaj ŝaltilon.
- **Haveno** - konekta punkto sur bloko. Eniga haveno (`IN`) prenas energion, eliga (`OUT`) donas ĝin.
- **Drato** - konekto de eliga haveno de unu bloko al eniga haveno de alia.
- **Reto (net)** - ĉiuj dratoj kaj havenoj, kiuj estas rekte konektitaj inter si.
- **Kuniĝo (Junction)** - punkto, kie pluraj dratoj kuniĝas en unu reton; ĝi ebligas debranĉigi draton de alia drato.
- **Grupo** - pluraj blokoj kunigitaj.
- **Klono** - kopio de grupo ligita al la originalo: ŝanĝo en unu klono ripetiĝas en ĉiuj, sed dratoj kaj kalkulo estas propraj.
- **Scenaro** - aro da kondiĉoj: kiujn parametrajn valorojn preni (minimumo, nominalo, maksimumo), kiujn blokojn ŝalti, kiujn ŝarĝajn profilojn apliki.
- **Ŝarĝa profilo** - kiel la potenco aŭ kurento de ŝarĝo ŝanĝiĝas laŭ tempo.
- **Skanado (sweep)** - kalkulo de multaj variantoj sur krado de parametraj valoroj.
- **Fenestraĵo** - grafikaĵo, tabelo, teksta noto aŭ paĝo metitaj rekte sur la skemon.
- **Variablo** - nomita nombro aŭ formulo de la projekto, kiun formuloj kaj tekstoj povas uzi.
- **Laborpunkto** - la rezulto de la kalkulo ĉe donitaj parametroj: tensioj, kurentoj, potencoj, perdoj kaj efikeco de ĉiu bloko kaj de la tuta sistemo.

## 2. Unua projekto: de malplena skemo ĝis raporto

1. Lanĉu Voltaris kaj alklaku **Nova** (aŭ Ctrl+N). Projekto estas unu dosiero kun la finaĵo `.voltaris`.
2. En la maldekstra panelo malfermu la langeton **Biblioteko**. En la kategorio de fontoj trovu **Tensia fonto** kaj alklaku ĝin - la bloko aperos sur la skemo. La saman komponanton eblas treni per la muso tien, kie vi volas.
3. Aldonu same konvertilon (ekzemple **DC-DC malaltiga 5 V (ĝenerala)**) kaj ŝarĝon (**Konstanta potenca ŝarĝo**).
4. Konektu la blokojn: trenu de la haveno `out` de la fonto al la haveno `in` de la konvertilo, poste de `out` de la konvertilo al `in` de la ŝarĝo.
5. Alklaku la fonton kaj en la **Propraĵoj** dekstre agordu la tension, ekzemple `12` (voltoj).
6. Ĉe la konvertilo agordu la eligan tension `5` kaj la efikecon `0.9`. Ĉe la ŝarĝo - la potencon `1`.
7. Premu **F5** (aŭ la butonon **Kalkuli**). La koloraj insignoj sur la blokoj kaj la stata breto montros la rezulton: ĉe la eligo de la konvertilo proksimume 5 V kaj 0,2 A, ĉe ĝia enigo proksimume 0,093 A je 12 V.
8. Konservu la projekton: Ctrl+S, poste elektu dosierujon kaj nomon.

Ni nun kompliku la projekton tiel, kiel oni faras por vera cirkvita plato.

9. **Donu nomojn al la blokoj.** Elektu la fonton kaj renomu ĝin en la propraĵoj al `VBat`, la konvertilon al `Buck5V`, la ŝarĝon al `Sensor`. La nomoj eniros formulojn kaj raportojn.
10. **Faru duan fonton.** Aldonu ankoraŭ unu **Tensian fonton**, nomu ĝin `VBat2`, agordu ankaŭ 12 V, kaj donu al ambaŭ fontoj rezistancon `0.1` omon.
11. **Kunigu la fontojn per diodoj.** Aldonu du blokojn **Aŭiga diodo** kaj konektu: `VBat` → diodo 1 → enigo de `Buck5V`, `VBat2` → diodo 2 → la sama enigo. Nun la fontoj dividas la ŝarĝon, kaj la diodoj malhelpas, ke unu ŝarĝu la alian.
12. **Aldonu kablon.** Metu **Kablon** inter la eligon de `Buck5V` kaj `Sensor`, agordu la rezistancon `0.05` omon.
13. **Agordu limojn.** Ĉe `Buck5V` en la sekcio de limoj indiku, ekzemple, eligan kurenton `1` A kaj perdon `2` W; ĉe `Sensor` - minimuman enigan tension `4.5` V. La diagnostiko nun avertos pri troŝarĝo.
14. **Agordu gamojn.** Ĉe `VBat` alklaku `↔` ĉe la tensio kaj tajpu 10…14 V; ĉe `Sensor` - potencon 0.5…1.5 W. Tiujn gamojn uzos scenaroj kaj skanadoj.
15. **Kreu scenarojn.** En la langeto **Scenaroj** alklaku **Norma aro** - aperos «Malalta enigo», «Alta enigo», «Maksimuma ŝarĝo» kaj «Plej malbona kazo». Elektu scenaron, alklaku **Uzi por kalkuloj** kaj denove F5.
16. **Komparu la scenarojn.** Alklaku **Kompari ĉiujn** kaj rigardu, kie la ŝarĝoj, perdoj kaj avertoj estas pli malbonaj.
17. **Rulu skanadon.** En la langeto **Skanadoj** aldonu akson: `VBat`, tensio, de 10 ĝis 14 kun paŝo 1. Rulu ĝin - vi ricevos tabelon de efikeco kaj perdoj por ĉiu eniga tensio.
18. **Aldonu ŝarĝan profilon.** En la langeto **Profiloj** kreu profilon por `Sensor`, ekzemple periodan: periodo 10 s, labortakto 50 %, alta nivelo 1.5 W, malalta 0.3 W. Difinu ĝin al la ŝarĝo en ĝiaj propraĵoj.
19. **Rulu la templinion.** En la langeto **Templinio** agordu la daŭron kaj alklaku **Ruli templinion**: vi vidos grafikaĵojn kaj la energion de la rulo.
20. **Kontrolu la ŝaltiĝon.** Agordu ĉe `Buck5V` eligan kapacitancon `100u`, ĉe la ŝarĝo - `10u`, kaj rulu la **Transiron** kun «Komenci de nulo». La pinta kurento montros, ĉu la kablo eltenas la enfluan kurenton.
21. **Kreu raporton.** Aldonu al la skemo **Tabelon** (rezultoj de la aktiva scenaro), **Tekston** kun la konkludoj kaj **Paĝon** ĉirkaŭ la bezonata parto, poste alklaku **Eksporti** kaj konservu la paĝon kiel PNG.
22. Konservu la projekton ankoraŭ unufoje.

Kion vi devus ricevi: skemon kun du rezervaj fontoj, konvertilo, kablo kaj ŝarĝo; kalkulitan laborpunkton; scenarojn, kiuj montras la plej malbonan kazon; skanadon, kiu montras la marĝenon de la eniga tensio; profilon kaj templinion; transiron kun enflua kurento; kaj raporton kun paĝo preta por eksporto. Ĉe ĉiu paŝo rigardu la **Diagnostikon**: ĝi diras, kio maliĝas.

## 3. La fenestro de la programo

- **Supra breto** - dosieroj (nova, malfermi, konservi, konservi kiel), eksporto, malfari kaj refari, kalkulo, iloj de la skemo (vicigi, grupoj, grafikaĵo, tabelo, teksto, paĝo), kaj dekstre la erarraporto, agordoj, helpo kaj subteno.
- **Maldekstra panelo** - du langetoj: **Projekto** (la skemo kiel arbo) kaj **Biblioteko** (katalogo de komponantoj). Ctrl+B faldas ĝin.
- **Centro** - langetoj **Skemo**, **Profiloj**, **Templinio**, **Transiro**, **Scenaroj**, **Skanadoj**, **SPICE** (retlisto), **Diagnostiko**. Langetojn eblas treni, dividi la areon kaj ŝanĝi ilian ordon; la aranĝo memoratas en ĉi tiu komputilo.
- **Propraĵoj (Inspektilo)** dekstre - parametroj de la elektita bloko, grafikaĵo, tabelo, teksto aŭ paĝo. Se nenio elektitas, ĝi montras la variablojn de la projekto.
- **Stata breto** malsupre - eraroj kaj avertoj, potenco de la fontoj, potenco de la ŝarĝoj, perdoj, efikeco kaj indikilo, ĉu AI-agento konektiĝis.
- **Minimapo** en angulo de la skemo helpas orientiĝi en granda projekto; ĝin eblas malŝalti en la agordoj.

La grandojn de la paneloj eblas ŝanĝi trenante la disigilojn. La aranĝon eblas restarigi en la agordoj.

## 4. Biblioteko de komponantoj

La biblioteko estas katalogo de pretaj blokoj. Komponantoj estas idealaj defaŭlte: sen parazita rezistanco, kun 100 % efikeco kaj sen limoj; agordu la realajn valorojn kaj limojn en la propraĵoj. La komponantoj grupigas laŭ kategorioj: **Fontoj**, **Konvertiloj**, **Ŝarĝoj**, **Pasive**, kaj ankaŭ **Ĉi tiu projekto** kaj **Propraj** (viaj).

- Tajpu parton de nomo en la serĉa kampo - la listo filtriĝos.
- Alklaku komponanton: ĝi aldoniĝos al la skemo apud la elektita bloko kaj, se io elektitas, konektiĝos al ĝi.
- Trenu komponanton per la muso - ĝi falos tien, kie vi lasas la butonon.
- **Ctrl+K** malfermas rapidan aldonon: komencu tajpi nomon, elektu per la sagoj kaj premu Enter. Tio estas pli rapida ol serĉi en la panelo.
- Vian blokon eblas konservi kiel komponanton: elektu ĝin, en la propraĵoj malfermu la sekcion de komponanto kaj alklaku **Konservi kiel komponanton…**, donu nomon kaj kategorion. Ĝi aperos en la projekta biblioteko.

## 5. Blokoj kaj iliaj parametroj

La parametroj de bloko redaktiĝas en la **Propraĵoj**. Valoron eblas tajpi kiel nombron kun prefikso kaj unuo (`4.7k`, `100m`, `2.5u`, `12V`, `500mA`) aŭ kiel formulon, kiu komenciĝas per `=`.

- **Fonto** - ideala tensia fonto kun ena rezistanco. Parametroj: tensio (`voltage`, V) kaj rezistanco (`resistance`, Ω). Nula rezistanco estas ideala fonto; ĉe pluraj paralelaj fontoj agordu rezistancon, alie la kurento ne dividiĝos inter ili.
- **Konvertilo** - regulata eligo. Parametroj: eliga tensio (`vout`, V), efikeco (`efficiency`, 0…1), eliga rezistanco aŭ falo (`rout`, Ω), eniga kaj eliga kapacitancoj (`cin`, `cout`, F). `rout` ebligas al paralelaj konvertiloj dividi la ŝarĝon anstataŭ «batali» inter si. `cin` kaj `cout` gravas nur en transiro.
- **Ŝarĝo** - konsumas potencon, kurenton aŭ kondutas kiel rezistanco; tiuj tri parametroj sumiĝas, la neuzataj estas nulaj. La parametro **Nombro** (`count`) metas plurajn identajn ŝarĝojn paralele: parametroj kaj limoj estas por unu ŝarĝo, kaj la rezulto estas ilia sumo. La nombro estas plena kaj almenaŭ 1. Estas ankaŭ kapacitanco (`capacitance`, F) kaj ĝia ESR (`esr`, Ω) - por transiro.
- **Kablo** - rezistanco (`resistance`, Ω) kaj induktanco (`inductance`, H). La rezistancon eblas kalkuli el la grandeco: formo, longo, materialo kaj temperaturo.
- **Konektilo** - pluraj sendependaj kontaktoj (pingloj) en unu bloko. Ĉiu pinglo havas propran paron IN/OUT, kontaktan rezistancon kaj kurentan limon; la perdo estas la sumo super la pingloj. La nombro de pingloj ŝanĝiĝas en la propraĵoj, kaj la havenoj sur la skemo sekvas ĝin; la bloko kreskas laŭ tutaj kradaj ĉeloj, kaj la dratoj de forigitaj pingloj foriĝas (malfari redonas ilin). Pinglo super sia kurenta limo estas raportata kun sia numero.
- **Aŭiga diodo** - diodo por kunigi fontojn: antaŭa tensio (`vf`, V je 1 A) kaj rezistanco (`ron`, Ω). La dioda sekcio akceptas punktojn el la datenaro (kurento kaj tensio); eksponenta kurbo estas adaptita al ili, kaj `vf` uziĝas kiam mankas punktoj.
- **Varmŝanĝo** - seria ŝaltilo kun protekto. Parametroj: rezistanco (`ron`), kurenta limo (`ilimit`, A), ŝaltiĝa tempo (`ramp`, s) kaj sub-tensia sojlo (`uvlo`, V). `ilimit` estas plafono, ne celvaloro: sub ĝi la ŝaltilo nur estas `ron`, ĉe ĝi la kurento teniĝas (ekzemple dum ŝargado de la kapacitanco post ĝi - por tio ĝi utilas). Ĝi estas parto de la modelo, do ĝi influas la kalkulon - malkiel la limoj de la bloko, kiuj nur estas kontrolataj poste. Se konstanta ŝarĝo bezonas pli ol `ilimit`, la ŝaltilo tenas la kurenton kaj la tensio post ĝi kolapsas.
- **Kuniĝo** - ĝi havas neniujn parametrojn: enigo kaj eligo estas unu reto.
- **Propra bloko** - konduto, kiun vi priskribas per formuloj de la kurentoj ĉe la havenoj.

**Efikecaj kurboj.** Konvertilo havas en la propraĵoj sekcion **Efikecaj kurboj**. Dum kurboj mankas, funkcias la konstanta `efficiency`; kiam kurboj ekzistas, tiu parametro markiĝas «neuzata». La butono **Krei kurbon** aldonas komencan kurbon por 12 V laŭ la nuna efikeco kaj la maksimuma eliga kurento. En la grafikaĵo punkton eblas treni, klako sur la kampon aldonas punkton, dekstra klako (aŭ Delete) forigas; en la tabelo sub la grafikaĵo valoroj agordiĝas precize. Punktoj devas iri laŭ kreskanta kurento, kaj la efikeco devas esti pli ol 0 kaj maksimume 100 %. Kurboj por diversaj enigaj tensioj aldoniĝas tekstforme (malfermu «Redakti kiel tekston»): unu linio por tensio, `12: 0.01=0.62, 0.1=0.85, 1=0.92` - tio estas 12 V, kaj paroj «kurento=efikeco». Ĉe pluraj kurboj aperas super la grafikaĵo langetoj laŭ eniga tensio.

**Grando de kablo.** Kablo havas en la propraĵoj sekcion **Grando**. Marku «Rezistanco el grandeco» kaj agordu la formon (ronda drato kun diametro, rektangula buso kun larĝo kaj dikeco aŭ donita sekca areo en mm²), la longon en metroj, la materialon kaj la temperaturon. La rezistanco kalkuliĝas kiel ρ(T) · longo / areo kaj aperas en la parametro `resistance`; permane ĝin tiam ne eblas tajpi. Se la rezistanco jam estas formulo, unue forigu la formulon. Por la materialo «Alia» eblas tajpi propran rezistivecon kaj temperaturan koeficienton.

Ĉiu bloko havas potencan butonon (⏻). Malŝaltita bloko ne partoprenas en la kalkulo kaj markiĝas **Malŝalta**. Se bloko estas ŝaltita, sed energio ne atingas ĝin (io antaŭ ĝi estas malŝaltita), ĝi montras **Sen potenco** kaj ankaŭ estas ekskludata.

## 6. Konektoj kaj dratoj

- Drato iras nur de `OUT` al `IN`. Blokon ne eblas konekti al si mem, nek konduki du dratojn inter la samaj havenoj.
- Trenu de haveno al haveno per la muso. Dum trenado la elektita haveno estas reliefigita per unu koloro kaj la haveno sub la kursoro per alia. Dratojn eblas movi kaj forigi per elektado kaj la klavo Del.
- Dratoj de diversaj retoj, kiuj kruciĝas, simple kruciĝas - nenia konekto. Konekton faras la punkto **Kuniĝo**: ĝi kunfandas plurajn dratojn en unu reton.
- Unu eligo povas nutri multajn enigojn, kaj en unu enigon eblas konduki plurajn dratojn. La punkto **Kuniĝo** necesas por debranĉigi draton de alia drato, anstataŭ tiri duan draton de la sama haveno.
- La aspekto de la skemo (dikeco, streketoj, anguloj, «saltado» de dratoj) ŝanĝiĝas en la agordoj en la langeto **Skemo**.

## 7. Laboro kun la skemo

- **Elekto**: alklaku blokon, trenu per la maldekstra butono rektangulon ĉirkaŭ pluraj blokoj aŭ premu Ctrl+A.
- **Movo**: trenu blokojn; la krado tenas ilin vicigitaj. **Vicigi** en la supra breto altiras la elektitajn blokojn al la krado.
- **Zomo kaj ŝovo**: la musrada zomas; la meza aŭ dekstra butono (aŭ spaco + trenado) movas vin tra la skemo.
- **Kopiado**: Ctrl+C kaj Ctrl+V, duobligo - Ctrl+D, forigo - Del.
- **Malfari kaj refari**: Ctrl+Z kaj Ctrl+Y (aŭ Ctrl+Shift+Z).
- **Nomoj de blokoj** ŝanĝiĝas en la propraĵoj. Nomo estas tondita ĉe la randoj, ne povas esti malplena, pli longa ol 100 signoj, enhavi stirsignojn aŭ egali la nomon de alia bloko. Ĝi uziĝas en formuloj kaj tekstoj, do donu al blokoj senchavajn nomojn: `VBat`, `Buck5V`, `Sensor`.
- **Grupoj**: elektu blokojn kaj alklaku **Grupi** (Ctrl+G). **Kloni grupon** (Ctrl+Shift+D) kreas ligitan kopion. **Malkunigi** (Ctrl+Shift+G) disigas la grupon. Etikedon de grupo eblas renomi per duobla klako; nomo de grupo estas ĝis 100 signoj. Trenu la etikedon por movi la tutan grupon.

## 8. Parametroj, formuloj, gamoj kaj variabloj

**Unuoj kaj tajpado de valoroj.** Nombron eblas skribi kun SI-prefikso: `p` (10⁻¹²), `n`, `u` aŭ `µ`, `m`, `k`, `M`, `G`, kaj kun la unuo de la kampo: `4.7k`, `100m`, `2.5u`, `12V`, `500mA`. Sen unuo la nombro kompreniĝas en la unuo de la kampo. La signo `%` signifas centonojn: `90%` estas `0.9`. La decimalan parton apartigu per punkto. Negativaj nombroj eblas nur tie, kie ili havas sencon (ekzemple tensio); potenco, rezistanco kaj kapacitanco ne.

**Formuloj de parametroj.** Komencu per `=`, ekzemple `= voltage * 2` aŭ `= min(5, vbat)`. Subtenataj estas nombroj, la operacioj `+ - * / **`, komparoj `< <= > >= == !=` (donas 1 aŭ 0), la kondiĉa esprimo `a ? b : c`, la funkcioj `min max abs sqrt exp ln pow`, nomoj de variabloj kaj referencoj al parametroj de aliaj blokoj: `Buck.vout`, kaj por nomoj kun spacoj `"Buck 5V".vout`. Ne ekzistas bukloj nek atribuoj: formulo ĉiam finiĝas.

**Gamoj.** La butono `↔` apud parametro agordas minimumon kaj maksimumon. Gamon bezonas scenaroj kaj skanadoj: el ĝi preniĝas la ekstremaj valoroj.

**Variabloj.** Se nenio elektitas, la propraĵoj montras la variablojn de la projekto. Variablo estas nomo kaj nombro (kun unuo). La valoro estas nombro aŭ formulo per aliaj variabloj: `rlim = 15`, `cur_lim = rlim * 10 / 1000.5`; formuloj de variabloj estas kalkulataj antaŭ la blokoj, kaj la ordo de la vicoj ne gravas. Ĝin eblas uzi en parametraj formuloj, limoj kaj tekstoj. La kalkulita valoro videblas sub la formulo kaj en la projekta arbo, kaj renomado de variablo ĝisdatigas la referencojn al ĝi. Nomoj estu senchavaj: `vbat`, `ambient`, `k_derate`.

**Referencoj en tekstoj.** En tekstaj notoj kaj surskriboj, kunaj krampoj enmetas valoron: `{name}` - variablon, `{Block.param}` - parametron de bloko, `{Block#p_loss}` - rezulton de kalkulo, `{system#p_loads}` - sumon de la sistemo. Se la nomo enhavas spacojn, metu ĝin en citilojn.

## 9. Kalkulo kaj rezultoj

- **F5** aŭ la butono **Kalkuli** trovas la laborpunkton.
- Kun ŝaltita **aŭtomata kalkulado** (en la agordoj) la skemo rekalkuliĝas post ĉiu ŝanĝo post momento. Alie rezulto malaktualiĝas post redakto, ĝis vi rekalkulos; malaktualaj nombroj montriĝas malforte.
- La **kalkulmotoro** elektiĝas en la agordoj: la propra solvilo de Voltaris (rapida) aŭ ngspice (ekstera programo). Rezulto memoras la kalkulmotoron, kiu ĝin faris. En la sama loko eblas kompari la du motorojn pri la nuna projekto.
- La **propraĵoj de bloko** montras ĝiajn tensiojn, kurentojn, potencojn, perdojn kaj efikecon.
- La **stata breto** montras la sumojn: potencon de la fontoj, potencon al la ŝarĝoj, perdojn kaj la tutan efikecon.
- La **arbostrukturo de la projekto** maldekstre montras la samajn valorojn apud la nomoj de blokoj kaj reliefigas blokojn kun problemoj.
- Rezultojn eblas montri sur la skemo: aldonu **Grafikaĵon**, **Tabelon** aŭ tekstan noton el la supra breto.

## 10. Diagnostiko, limoj kaj rimarkoj

La langeto **Diagnostiko** kolektas ĉion, kion trovis la kalkulo:

- **Eraroj** - la kalkulo neeblas aŭ estas malĝusta: neniu fonto, enigo ne konektita, malĝusta formulo, motoro nehavebla.
- **Avertoj** - la kalkulo eblas, sed la rezulto suspektindas: ideala fonto paralele kun aliaj, ununura efikeca kurbo, efikeco ekster la datuma gamo, ŝarĝo ne ricevas la petitan potencon, ngspice ne trovita.
- **Rimarkoj (findings)** - malfortaj lokoj de la projekto: limo preterpasita, parametro proksima al sia limo, malalta efikeco, unu bloko kaŭzas la plej grandan parton de la perdoj, ununura fuŝpunkto senpotencigas ŝarĝojn.

**Limoj** agordiĝas en la propraĵoj de bloko, en la sekcio de limoj. Temas pri maksimumaj kurentoj kaj potencoj, minimumaj kaj maksimumaj tensioj - la analizo kontrolas ilin kaj levigas rimarkon ĉe preterpaso. Malplena kampo signifas «sen limo». Limo neniam ŝanĝas la kalkulon mem: ĝi estas kontrolata nur poste. Kampo akceptas nombron aŭ formulon per variabloj kaj blokaj parametroj: `= cur_lim * 0.9`. Ĉiu speco de bloko havas propran aron. Ankaŭ la kunagordo de protektoj estas kontrolata: la fandiloj sube sumiĝas kiel potenco kun la branĉa tensio kaj la efikeco de konvertiloj survoje; se tio superas supran fandilon, rimarko diras, ke ĝi povas agi antaŭ ili ĉe plena ŝarĝo:

- **Fonto** - eliga kurento, eliga potenco.
- **Konvertilo** - eniga kaj eliga kurento, eniga kaj eliga potenco, perdo, minimuma kaj maksimuma eniga tensio.
- **Ŝarĝo** - minimuma kaj maksimuma eniga tensio, eniga kurento.
- **Kablo** - eniga kurento, perdo, maksimuma eniga tensio.
- **Konektilo** - suma eniga kurento, perdo.
- **Aŭiga diodo** - eniga kurento, perdo.
- **Varmŝanĝo** - eniga kurento, perdo, maksimuma eniga tensio.
- **Propra bloko** - ĉiuj kurentoj kaj potencoj, perdo, minimuma kaj maksimuma eniga tensio.
- **Kuniĝo** - neniuj limoj.

**Fidindeco.** La panelo «Diagnostiko» montras, apud la problemoj, la minimajn tranĉarojn de pluraj blokoj - aroj de blokoj, kies komuna fuŝo lasas ŝarĝon sen potenco - kaj la sekvojn de fuŝoj, kiuj aldonas ion novan: perditajn ŝarĝojn aŭ novajn limpreterpasojn. Aro de unu bloko jam estas listigita supre kiel ununura fuŝpunkto kaj ne ripetiĝas ĉi tie. Fuŝoj estas rekalkulitaj kun la skemo: aŭtomate post redaktoj aŭ per la butono «Kalkuli», laŭ la agordo de aŭtomata kalkulo. Ĉe kurta cirkvito (en ŝarĝo aŭ seria elemento), fandilo kies eniga kurenta limo estas preterpasita konsideriĝas aginta: la plej malsupra malfermiĝas unue, poste la skemo estas rekalkulita kaj la supraj kontrolataj denove. La raporto montras, kiuj fandiloj agis kaj kiuj aliaj ŝarĝoj restis sen potenco. La raporto estas tabelo: la fuŝo, la fandiloj kiuj malfermiĝis, la ŝarĝoj sen potenco, la novaj limpreterpasoj kaj ĉu la kalkulo konverĝis. Tio estas simpligita modelo: temp-kurentaj kurboj kaj selektiveco ne estas konsiderataj.

## 11. Scenaroj

Scenaro estas varianto de la kondiĉoj de kalkulo. Ĝi necesas, kiam parametroj havas gamon `↔`.

- Aldonu scenarojn en la langeto **Scenaroj**.
- Por ĉiu parametro kun gamo elektu **Min**, **Nom** aŭ **Max**.
- La **Norma aro** kreas tipajn scenarojn el la gamoj: malalta enigo, alta enigo, maksimuma ŝarĝo kaj la plej malbona kazo.
- En scenaro eblas ŝalti aŭ malŝalti unuopajn blokojn kaj doni al ŝarĝoj aliajn profilojn.
- La butono **Uzi por kalkuloj** igas la scenaron aktiva: la skemo kaj tabeloj kalkuliĝas laŭ ĝi.
- **Kompari ĉiujn** rulas la scenarojn kaj komparas ŝarĝojn, perdojn, erarojn kaj avertojn.

Scenaroj ne ŝanĝas la projekton - ili ŝanĝas, kiel ĝi kalkuliĝas.

## 12. Skanadoj

Skanado estas kalkulo sur krado de valoroj, kiam vi volas vidi dependon, ne unu varianton.

- En la langeto **Skanadoj** aldonu akson: blokon kaj ĝian parametron aŭ projekta variablo, de, ĝis, paŝo.
- Pluraj aksoj donas plurdimensionan kradon.
- Unu skanado povas kalkuli maksimume 10 000 kazojn.
- Rulu la skanadon: ĉiu kazo kalkuliĝas aparte, en propra procezo, do unu fiasko ne haltigas la aliajn.
- La rezultoj montras la staton, erarojn kaj sumojn de ĉiu kazo; malsukcesaj provoj ripetiĝas.
- Skanadon eblas nuligi, kaj ĝian rezulton forigi. Se la skemo ŝanĝiĝis post la rulo, la rezulto markiĝas malaktuala.

Skanadoj taŭgas por kontroli marĝenon: kiel ŝanĝiĝas efikeco aŭ perdoj kun eniga tensio, kapacitanco, rezistanco de kablo.

## 13. Ŝarĝaj profiloj kaj templinio

**Profilon** priskribas la ŝanĝiĝon de ŝarĝo laŭ tempo. En la langeto **Profiloj** kreu profilon kaj elektu ĝian formon:

- **Konstanta** - unu valoro.
- **Tabelo** - punktoj «tempo - valoro»; interpolado lineara aŭ ŝtupa.
- **Perioda** - periodo, labortakto, alta kaj malalta niveloj, prokrasto.
- **Statoj** - nomitaj niveloj kaj sinsekvo de statoj.

Profilo agordas potencon aŭ kurenton. Difinu profilon al ŝarĝo en ĝiaj propraĵoj (sekcio de profilo) - tiam en transiro kaj templinio la ŝarĝo sekvos ĝin.

La **templinio** kalkulas la skemon ĉe ĉiu momento de la profiloj kaj montras grafikaĵojn de tensio, kurento kaj potenco, la energion de la rulo, prenitan kaj perditan energion, kaj pintajn valorojn. Se iuj momentoj ne finiĝis, ili listiĝas kaj preterlasiĝas.

## 14. Transiro

La langeto **Transiro** modelas la skemon laŭ tempo kun kapacitancoj, induktancoj kaj transiraj reĝimoj. Gravaj parametroj ĉi tie estas `cin`, `cout`, `capacitance`, `esr`, `inductance`, `ramp` kaj `ilimit`.

- Agordu la simuladan tempon kaj paŝon (maksimume 5000 punktoj).
- **Komenci de nulo** ŝaltas la fontojn je tempo nulo kaj traktas kondensatorojn kaj induktilojn kiel malplenajn - tiel videblas la enflua kurento ĉe ŝaltiĝo.
- La kreska tempo de la fonto agordas, kiom glate ili ŝaltiĝas.
- Ŝarĝoj povas sekvi siajn profilojn.
- La rezulto montras tensiojn (komenco, fino, minimumo, falo, superpintaĵo, establiĝa tempo) kaj kurentojn (pinto, momento de la pinto, fino, proporcio de la pinto) - oportune por kontroli enfluajn kurentojn kaj marĝenon de kondensatoroj.

La transiro kalkuliĝas en ngspice; se ĝi ne estas instalita, la langeto avertos pri tio.

## 15. Fenestraĵoj sur la skemo kaj eksporto

El la supra breto eblas aldoni al la skemo:

- **Grafikaĵon** - montras la kurbojn de la lasta templinia aŭ transira rulo. Grafikaĵo havas unu akson, do ĉiuj kurboj havas unu unuon. La kurbojn oni elektas en la propraĵoj de la grafikaĵo.
- **Tabelon** - vicoj kaj kolumnoj kun rezultoj de la lasta rapida kalkulo de la aktiva scenaro: blokoj aŭ sumoj de la sistemo, agordeblaj kolumnoj (tensioj, kurentoj, potencoj, perdoj, efikeco).
- **Tekston** - noton kun Markdown (titoletoj, grasa, kursiva, kodo, listoj) kaj referencoj al valoroj.
- **Paĝon** - kadron de raporta paĝo. Ĉio, kio kuŝas en ĝi, treniĝas kune kun ĝi per ĝia titolo.

**Eksporto** konservas la skemon aŭ unu paĝon kiel PNG aŭ SVG. Eblas elekti la tutan skemon aŭ apartan paĝon, kaj la akron de PNG de 1 ĝis 8. Tro grandan skemon (pli ol 400 blokoj) ne eblas eksporti tutan - malgrandigu la areon aŭ dividu ĝin en paĝojn.

## 16. Grupoj kaj klonoj

Grupo kunigas blokojn por labori kun ili kune. Klono estas kopio de la grupo ligita al la originalo:

- Ŝanĝoj en unu klono (renomigo, parametroj, aldono aŭ forigo de bloko) ripetiĝas en ĉiuj klonoj.
- Dratoj, konektoj kaj kalkulo estas propraj de ĉiu klono.
- Tio oportunas por ripetaj nodoj: pluraj identaj nutraj kanaloj, rezervaj branĉoj, blokoj kun la sama ŝarĝo.

## 17. Dosieroj, ekzemploj kaj erarraportoj

- Projekto konserviĝas en unu dosiero `.voltaris` (la formato RON kun versia numero). Pli nova dosiero ol la programo komprenas ne malfermiĝos - vi ricevos eraron pri la formatversio.
- **Nova**, **Malfermi…**, **Konservi**, **Konservi kiel…** estas en la supra breto kaj per Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S.
- Kiam fenestro kun nekonservitaj ŝanĝoj fermiĝas, la programo demandas, ĉu konservi ilin.
- En la dosierujo `examples/` estas pretaj projektoj: marsa veturilo, rezerva nodo, servila rako, plurkanala sistemo kaj grandaj kradoj por kontroli rendimenton. Oportune malfermi kaj malkonstrui ilin por vidi, kiel aspektas bona projekto.
- La butono de **erarraporto** konservas kopion de la projekto, la lastajn liniojn de la interfaca protokolo kaj ekrankopion en la dosierujon `bugs/` apud la programo. Nenio sendiĝas ie: aldonu la dosierojn al via mesaĝo mem.

## 18. Agordoj

Malfermiĝas per la butono de dentrado:

- **Lingvo** - angla, rusa aŭ esperanto. Ŝanĝiĝas tuj kaj memoratas en ĉi tiu komputilo.
- **Etoso** - de hela ĝis alta kontrasto.
- **Kalkulmotoro** - la propra solvilo de Voltaris aŭ ngspice; en la sama loko ankaŭ komparo de la du motoroj.
- **Aŭtomata kalkulado** - rekalkuli post ĉiu ŝanĝo.
- **Minimapo** - montri la mapon de la skemo en la angulo.
- **Skemo** - koloroj, krado (montrita aŭ ne, ĝia formo kaj koloro; la paŝo estas fiksita), dratoj, havenoj kaj bloka formo de la desegnaĵo.
- **MCP** - loka servilo por AI-agento.
- **Restarigi aranĝon** - redoni al la paneloj iliajn originajn grandojn.

Agordoj konserviĝas en la komputilo, ne en la projekto.

## 19. AI-agento (MCP)

En la agordoj, en la langeto **MCP**, Voltaris povas lanĉi lokan MCP-servilon, per kiu AI-agento redaktu kaj kalkulu la malfermitan projekton per iloj. La agento vidas la saman staton kiel la fenestro: ĉiu ŝanĝo videblas kaj povas esti malfarita.

- **Ŝalti** lanĉas la servilon.
- **Pordo** - de 1024 ĝis 65535.
- **Rajtoj**: «Nur legado» - la agento vidas la projekton kaj la lastajn rezultojn, sed ŝanĝas nenion. «Legado kaj kalkulado» - ĝi ankaŭ povas kalkuli kaj ruli skanadojn, la projekto ne ŝanĝiĝas. «Legado, kalkulado kaj redaktado» - ĝi povas aldoni kaj forigi blokojn, ŝanĝi parametrojn, malfermi kaj konservi dosierojn en la projekta dosierujo.
- **Dosierujo** limigas, kie la agento povas malfermi kaj konservi projektojn.
- **Ĵetono** - la sekreto, kiun la agento devas sendi: kiu havas ĝin, povas uzi la servilon dum ĝi funkcias.
- La indikilo en la stata breto lumas, dum agento estas konektita.

**Kiel konekti agenton.** Ŝaltu la servilon, elektu la rajtojn kaj la dosierujon. La sekcio MCP montras pretan konektan komandon (por Claude Code) - kopiu ĝin per la butono kaj plenumu en terminalo aŭ aldonu al la agordoj de la agento. La komando enhavas la ĵetonon, do ne publikigu ĝin. Dum la agento ne konektiĝis, la stato estas «ŝaltita, atendas agenton»; post konekto la indikilo en la stata breto ekbrilos. La ĵetonon eblas kaŝi, montri aŭ anstataŭigi per nova - nova ĵetono haltigas la malnovan.

## 20. Propra bloko

Propra bloko necesas, kiam la pretaj modeloj ne sufiĉas: vi mem agordas ĝian konduton per formuloj de la kurentoj ĉe la havenoj. Malfermu la propraĵojn de la bloko kaj la sekcion de la modelo - tie redaktiĝas la modela teksto.

La sintakso estas unu esprimo por linio:

- `param name = value` - parametro, ĝi aperos en la propraĵoj de la bloko;
- `let name = formula` - meza valoro;
- `current port = formula` - kurento ĉe haveno (ekzemple `current in = ...` kaj `current out = ...`);
- `table name` - tabela funkcio kun linioj `x:`, `y:` kaj `z:`.

Simpla ekzemplo - fonto de 5 V kun eliga rezistanco 0.05 Ω:

- `param vout = 5`
- `param rout = 0.05`
- `current out = (V_out - vout) / rout`
- `current in = -(V_out - vout) / rout`

Kiam la eligo falas sub `vout`, la kurento ĉe la eliga haveno estas negativa (la bloko donas energion), kaj ĉe la eniga pozitiva (la bloko prenas ĝin).

Tabelo difinas funkcion de unu aŭ du argumentoj:

- `table eta`
- `x: 0 0.5 1`
- `y: 12 24`
- `z: 0.8 0.9 0.92`
- `z: 0.82 0.93 0.95`

Ĉi tie `eta(0.5, 12)` estas 0.9 kaj `eta(0.5, 24)` estas 0.93. Sen linio `y:` la tabelo prenas unu argumenton: `eta(x)`.

En formuloj haveblas la havenaj tensioj `V_in` kaj `V_out`. Komentoj komenciĝas per `#`. Kurento, kiu fluas de la reto en la blokon, estas pozitiva; eliga haveno, kiu donas kurenton, donas negativan nombron. La formuloj kontroliĝas: se estas eraro, ĝia teksto aperos sub la kampo.

## 21. Klavaro kaj muso

- La musrada zomas la skemon; la meza aŭ dekstra butono, aŭ spaco kun trenado, ŝovas ĝin.
- La maldekstra butono sur malplena loko desegnas elektan rektangulon.
- Del forigas la elekton; Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+D kopias, eltondas, algluas, duobligas.
- Ctrl+Z, Ctrl+Y malfaras kaj refaras.
- F5 kalkulas; F1 malfermas ĉi tiun helpon.
- Ctrl+K rapide aldonas komponanton.

La precizaj klavkombinoj estas en la tabelo ĉe la fino de la helpo.

## 22. Kontrola listo por bona projekto

- **Unu bloko, unu funkcio.** Ne miksu konvertilon kaj protekton en unu bloko, se ili povas esti apartaj.
- **Senchavaj nomoj.** `VBat`, `Buck5V`, `CanBus`, ne `Block 7`. Nomoj eniras formulojn kaj raportojn.
- **Realaj gamoj.** Agordu `↔` por la eniga tensio, ŝarĝo, toleroj de rezistancoj kaj kapacitancoj - tiam scenaroj kaj skanadoj montros la veran marĝenon.
- **Limoj.** Enmetu la maksimumajn kurentojn kaj tensiojn el la dokumentaro de la komponantoj - la diagnostiko antaŭe avertos pri troŝarĝo.
- **Ne idealigu la fontojn.** La ena rezistanco de fonto kaj `rout` de konvertilo igas la dividon de kurentoj reala.
- **Efikecaj kurboj.** Se la konvertilo havas fabrikajn kurbojn, anstataŭigu per ili la konstantan efikecon - la rezulto ĉe diversaj ŝarĝoj fariĝos pli honesta.
- **Kontrolu la ekstremojn.** La scenaroj «malalta enigo», «alta enigo», «maksimuma ŝarĝo» kaj «plej malbona kazo» estas la minimumo por ĉiu projekto.
- **Legu la diagnostikon.** Riparu erarojn, kontrolu avertojn, kaj ĉe rimarkoj pri limoj decidu, ĉu temas pri marĝeno aŭ troŝarĝo.
- **Kontrolu la transirojn.** La enflua kurento kaj la falo ĉe ŝaltiĝo ofte pli gravas ol la laborpunkto; por tio agordu kapacitancojn, induktancojn kaj rulu transiron.
- **Komparu la motorojn.** Se rezulto suspektindas, rulu la projekton en ambaŭ motoroj kaj rigardu la diferencojn.
- **Konservu la etapojn.** Versioj de la projekto en apartaj dosieroj helpas vin reveni al funkcianta stato.
- **Faru la raporton.** Disigu la blokojn sur paĝojn, aldonu tekstajn notojn kun la kalkuloj kaj eksportu la paĝojn kiel PNG aŭ SVG.

## 23. Oftaj problemoj

- **Bloko markita «Sen potenco».** Antaŭ ĝi estas malŝaltita bloko aŭ mankas drato de fonto. Ŝaltu la ĉenon aŭ kontrolu la konektojn.
- **Bloko «Malŝalta».** Premu ĝian potencan butonon aŭ ŝaltu ĝin en la propraĵoj.
- **La nombroj malaktualiĝis.** La skemo ŝanĝiĝis post la kalkulo - premu F5 aŭ ŝaltu aŭtomatan kalkuladon.
- **«Ideala fonto paralele kun aliaj».** Agordu la enan rezistancon de la fontoj.
- **La ŝarĝo ne ricevas potencon.** La fonto aŭ konvertilo ne povas doni la petitan; kontrolu limojn, rezistancojn kaj kurentojn.
- **La transiro estas malplena aŭ avertas.** Necesas kapacitancoj kaj induktancoj, instalita ngspice kaj ĝustaj tempo kaj paŝo.
- **Neniu grafikaĵo.** Unue rulu templinion aŭ transiron; grafikaĵo montras iliajn kurbojn.
- **Eraro pri formatversio.** La dosiero konserviĝis per pli nova Voltaris - malfermu ĝin tie.
- **Formulo ne akceptiĝas.** Kontrolu la nomojn de variabloj, krampojn kaj referencojn al blokoj; la mesaĝo sub la kampo diros, kio maliĝas.
- **La MCP-pordo estas okupata.** Elektu alian pordon aŭ fermu la programon, kiu ĝin uzas.
- **La agento ne konektiĝas.** Kontrolu, ke la servilo estas ŝaltita, la ĵetono kongruas, la dosierujo ekzistas kaj la rajtoj sufiĉas.
