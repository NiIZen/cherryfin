# The invented collection of the demo. Columns: title|year|minutes|genres|age|score|scene|palette|figure|type|overview
import json
M='''The Last Lighthouse|2026|98|Drama,Mystery|6|8.4|sea|dawn|lighthouse|serif|The keeper of a remote lighthouse refuses to switch off the lamp on its final night, because someone out there is still answering its signal.
Amber Skies|2024|127|Adventure,Drama|12|7.9|dunes|amber|walker|wide|Two rival pilots crash in the same desert and have to share one compass, one bottle of water and a very long walk home.
Beneath the Quiet Sea|2023|112|Documentary|0|8.1|deep|teal|whale|wide|A marine biologist follows one old whale through a whole year and discovers a song nobody has ever recorded.
Blackout City|2022|118|Thriller,Action|16|7.4|city|noir|walker|heavy|When the lights go out across a city of nine million, a night nurse is the only one who knows it was no accident.
A House on Crow Hill|2021|96|Horror|16|6.9|hill|blood|house|gothic|The rent was cheap, the view was wonderful, and the attic was supposed to be empty.
Cobalt|2025|104|Science Fiction,Thriller|12|7.6|rings|cobalt||heavy|A chemist invents a colour that people cannot forget. Then she starts to see it everywhere.
Dust Choir|2020|131|Western|16|7.8|dunes|rust|rider|slab|Four outlaws hide in an abandoned church and find themselves leading the choir of a town without hope.
Echoes of Arden|2019|109|Fantasy,Drama|12|7.3|forest|moss|deer|serif|Every hundred years the forest repeats one day. This time somebody remembers it.
Ember and Ash|2025|142|Fantasy,Adventure|12|8.2|volcano|fire|castle|serif|The last fire mage guards a sleeping mountain, until her own sister comes to wake it.
Firefly Summer|2018|94|Family,Drama|0|7.7|forest|summer|kids|script|Three cousins, one broken radio and the summer in which the village learned to look up again.
Foxglove|2022|101|Mystery,Crime|12|7.2|forest|plum|walker|serif|A village doctor grows poisonous flowers. Everybody knows. Nobody asks why.
Giants of Skarn|2023|138|Fantasy,Adventure|12|7.5|peaks|ice|castle|heavy|The mountains were only sleeping. A shepherd boy happens to know the word that wakes them.
Gravity Garden|2024|108|Science Fiction,Family|6|7.8|space|violet|astronaut|wide|On a station above Neptune an old gardener grows the first tree that has never known a down.
Hollow Creek|2017|89|Horror,Mystery|16|6.6|forest|fog|house|heavy|The creek has been dry for forty years. Last night it started to whisper.
Hummingbird|2021|99|Drama,Music|6|7.4|waves|coral||script|A retired conductor gets one last orchestra: twelve teenagers who have never played together.
Iron Tide|2020|124|Action,Drama|16|7.1|storm|steel|boat|heavy|A tugboat crew steers straight into the storm that everybody else is running from.
Jupiter Kids|2025|92|Animation,Family|0|7.9|space|candy|rocket|round|Five children build a spaceship out of a garden shed. It works a little too well.
Kestrel|2024|116|Action,Thriller|12|7.0|peaks|dusk|plane|heavy|A mountain rescue pilot has twelve minutes of fuel left and four people to bring home.
Kilometer Zero|2019|103|Drama,Comedy|6|7.6|road|dawn|car|slab|A father and a daughter drive a delivery van across a whole continent without saying a word. For three days.
Last Dance in Palermo|2022|107|Romance,Music|6|7.5|city|amber|couple|script|Two dance teachers who cannot stand each other have to win one tango together.
Lemon Street|2023|95|Comedy|0|7.2|waves|lemon||round|Six neighbours, one parking space and a feud that ends up in parliament.
Midnight at the Odeon|2024|102|Drama,Romance|6|7.8|city|violet|couple|wide|An old cinema shows one last film. The projectionist quietly keeps adding reels.
Moon Shop|2021|88|Family,Comedy|0|7.6|hill|night|shop|round|Uncle Otto sells moonlight by the bottle, until one evening the sky stays dark.
Neon Harbor|2025|121|Crime,Thriller|16|8.0|grid|neon|car|heavy|A courier has one night to return a suitcase that she never opened to a man who does not exist.
Night Train to Varna|2020|111|Thriller,Mystery|12|7.7|peaks|night|train|serif|Eleven passengers, one conductor and a compartment that is not on any plan.
Northbound|2018|105|Adventure|6|7.3|aurora|ice|walker|wide|A retired postman walks to the Arctic Circle to deliver one last letter.
October Ghosts|2019|91|Comedy,Fantasy|6|7.1|hill|pumpkin|house|gothic|The ghosts of an old hotel have a problem: the new guests are far scarier than they are.
Operation Nightjar|2023|129|Action,Thriller|16|7.2|city|steel|plane|slab|A retired codebreaker receives a message in the cipher that she herself invented.
Orbit of Silence|2026|134|Science Fiction,Drama|12|8.6|space|ember|astronaut|wide|For eleven years a lone astronaut has been listening to the edge of the solar system. Today it says her name.
Paper Moons over Lisbon|2021|106|Romance,Comedy|0|7.5|waves|sunset|couple|script|She folds paper moons, he repairs clocks. They only ever meet when the trams stop.
Pip and the Cloud Whale|2024|86|Animation,Family|0|8.3|clouds|candy|whale|round|A very small girl befriends a very large whale that has got lost in the weather.
Quiet Machines|2022|113|Science Fiction|12|7.7|rings|mint||wide|The robots have stopped working. They say they would like to hear a story first.
Red Meridian|2025|126|Science Fiction,Adventure|12|7.9|dunes|mars|astronaut|heavy|The first town on Mars votes on whether it still belongs to Earth.
Saturn Motel|2020|97|Comedy,Science Fiction|6|7.4|space|gold|rocket|slab|The last motel before deep space has forty rooms, one lamp and very odd regulars.
Seven Rivers|2017|119|Adventure,Drama|6|7.6|peaks|summer|boat|serif|To save her valley, a boat builder paddles all the seven rivers that lead to the capital.
Static|2023|93|Thriller,Horror|16|6.8|rings|noir||heavy|A radio host answers a caller who is reading tomorrow's news.
Tidebreaker|2024|122|Action,Adventure|12|7.0|storm|teal|boat|slab|The biggest wave ever measured is four days away. One woman wants to ride it.
The Balloon Race|2019|90|Family,Adventure|0|7.8|clouds|sunset|balloons|round|Around the island in eighty hours, with a goat as the co-pilot.
The Cartographer's Daughter|2022|133|Adventure,Romance|6|8.0|peaks|dawn|walker|serif|She inherits a map with one mistake in it, and the mistake turns out to be the only true place on it.
The Glass Orchard|2021|110|Drama|12|7.4|forest|blossom|walker|serif|A glassblower makes apple trees for a town where nothing wants to grow any more.
The Long Way to Mira|2023|115|Drama,Adventure|6|7.7|road|sunset|car|wide|A bus full of strangers misses its exit and decides to simply keep going.
The Umbrella Thief|2018|92|Comedy,Crime|0|7.5|city|rain|umbrella|round|Someone steals every umbrella in town. The very next day it rains for a week.
Under Polar Lights|2025|84|Documentary|0|8.2|aurora|aurora|cabin|wide|One winter, one cabin and four months without a sunrise.
Vanishing Blue|2020|108|Mystery,Drama|12|7.3|deep|cobalt|diver|wide|A free diver comes back after nineteen minutes and insists that she was gone for a year.
Velvet Getaway|2024|100|Action,Comedy|12|7.6|grid|velvet|car|script|The best getaway driver of the coast has finally passed her driving test.
Winterlight|2021|98|Thriller,Drama|12|7.5|aurora|night|cabin|serif|Snowed in with five old friends and a sixth cup on the table.
Yesterday's Weather|2022|101|Science Fiction,Romance|6|7.9|clouds|dusk|kids|serif|A weather presenter notices that her forecasts are always right, just one day late.
Zephyr Nine|2026|136|Science Fiction,Action|12|8.1|space|cobalt|rocket|slab|Nine ships left. The ninth one is on its way back, and nobody aboard has aged.'''
T='''Harbor Lights|2024|52|Drama,Mystery|6|8.5|sea|sunset|lighthouse|serif|In a small harbour town every light belongs to somebody. One of them has not been lit for twenty years.
Deepwater Station|2025|48|Science Fiction,Thriller|12|8.3|deep|teal|diver|wide|Six researchers live on the sea floor. The seventh bunk is warm.
The Ninth District|2023|55|Crime|16|8.0|city|noir|walker|slab|An inspector without a badge and a district without a map.
Moss and Stone|2022|45|Family,Drama|0|7.8|forest|moss|kids|serif|A family restores an old mill and finds out who has been keeping it in repair.
Small Planet|2025|50|Documentary|0|9.0|clouds|summer|balloons|round|A journey to the smallest creatures with the biggest plans.
Crown of Cinders|2024|61|Fantasy,Adventure|12|8.4|volcano|ember|castle|serif|Five houses fight over a throne that burns everyone who sits on it.
Signal Lost|2026|42|Science Fiction,Mystery|12|7.9|aurora|mint|cabin|heavy|A polar station receives its own distress call, dated next week.
The Baker's Alibi|2021|44|Comedy,Crime|0|7.7|waves|lemon||round|He gets up at three every morning, which makes him a suspect in absolutely everything.
Wild Coast|2023|47|Documentary|0|8.6|storm|steel|whale|wide|Where the land ends, the good stories begin.
Paper Dragons|2024|24|Animation,Family|0|8.1|peaks|candy|dragon|round|Two brothers fold a dragon. In the morning it wants breakfast.
Cold Meridian|2020|54|Thriller|16|7.6|peaks|ice|train|heavy|One border, two agents and a train that never arrives on the other side.
Room 19|2022|38|Horror,Mystery|16|7.4|hill|plum|house|gothic|There are only eighteen rooms in the hotel. The bell for the nineteenth keeps ringing.
Starling Avenue|2025|32|Comedy,Romance|0|7.9|city|sunset|couple|script|A street, a cafe and everybody who should really be at work by now.
Low Orbit|2023|49|Science Fiction,Comedy|6|8.2|space|gold|astronaut|slab|The cleaning crew of a space station saves the world. Again. In the night shift.'''
P=['Ines Halloran','Matteo Varga','Priya Lindqvist','Jonah Okafor','Clara Winterfeld','Teo Marchetti','Amara Sund','Felix Arbogast','Noor Castellan','Ivo Brandt','Mei Tanaka-Ross','Solomon Pryce','Greta Vasile','Rafael Quill','Hanna Osterberg','Dario Finch','Leila Montrose','Oskar Wyndham','Yuna Feldspar','Caspar Holt','Nadia Ferrow','Emil Sorrento','Tessa Blackwood','Arjun Mercer']
R=['Ida','The Keeper','Captain Rourke','Marlow','Dr. Sen','Old Per','Juno','Inspector Vale','Tomas','The Stranger','Wren','Agnes','Kit','Commander Oyelaran','Mina','Silas']
# Titles that are not in the library: missing parts of a series (last column: the film it belongs to) and finds for "light".
W='''Northbound: The Long Night|2020|101|Adventure|6|7.4|aurora|night|cabin|wide|The postman is snowed in with a letter that must not arrive.|m25
Saturn Motel: Checkout|2022|94|Comedy,Science Fiction|6|7.2|space|mint|rocket|slab|Room 41 has never existed. Somebody has just booked it.|m33
Kilometer One|2022|99|Drama,Comedy|6|7.5|road|sunset|car|slab|Father and daughter drive home again. This time they talk.|m18
Iron Tide: Undertow|2023|121|Action,Drama|16|7.0|storm|teal|boat|heavy|What the storm sank is coming back up.|m15
November Ghosts|2021|93|Comedy,Fantasy|6|7.0|hill|fog|house|gothic|The hotel is closed for the season, which the ghosts have been looking forward to all year.|m26
Shadows of Arden|2022|114|Fantasy,Drama|12|7.6|forest|plum|deer|serif|The forest remembers her as well.|m7
The Umbrella Thief Returns|2021|90|Comedy,Crime|0|7.1|city|coral|umbrella|round|Now the raincoats are gone too.|m41
Hollow Creek: Downstream|2019|91|Horror,Mystery|16|6.4|forest|night|house|heavy|Everything that whispers has to come out somewhere.|m13
Seven Rivers: The Delta|2020|117|Adventure,Drama|6|7.3|peaks|dawn|boat|serif|The last river has a hundred mouths.|m34
Vanishing Blue: Surface|2023|105|Mystery,Drama|12|7.4|deep|violet|diver|wide|She was not the only one who came back.|m43
Lightweavers|2024|108|Fantasy,Adventure|6|7.9|aurora|aurora|walker|serif|Two sisters mend the northern lights by hand.|
Nine Lights North|2025|97|Drama|6|7.7|sea|dusk|lighthouse|wide|Nine lighthouses, one bicycle and a promise.|
City of Rain and Light|2022|112|Romance,Drama|6|7.5|city|rain|couple|script|They only see each other in puddles.|
The Lamplighter's Holiday|2023|89|Family,Comedy|0|7.6|hill|gold|shop|round|For one week the town has to do without him.|
Slow Light|2026|126|Science Fiction,Mystery|12|8.0|rings|cobalt||wide|The signal is four hundred years old and it answers their questions.|'''
def rows(t,k): 
    o=[]
    for n,l in enumerate(t.splitlines()):
        a=l.split('|'); o.append(dict(id=f'{k}{n}',title=a[0],year=int(a[1]),mins=int(a[2]),genres=a[3].split(','),age=int(a[4]),score=float(a[5]),scene=a[6],pal=a[7],fig=a[8],type=a[9],text=a[10],seed=n*7+(3 if k=='m' else 211)))
    return o
D=dict(movies=rows(M,'m'),shows=rows(T,'x'),wishes=[r|{'of':l.split('|')[11]} for r,l in zip(rows(W,'mw'),W.splitlines())],people=P,roles=R)
if __name__=='__main__': json.dump(D,open('data.json','w'),indent=0); print(len(D['movies']),len(D['shows']),len(P))
