<h1 align="center">Smooth</h1>

<p align="center"><strong>Un shell para Windows 11: una barra de islas de vidrio y una pill que crece en lo que necesitas.</strong></p>

<p align="center">
  <a href="https://github.com/Abrahamism/smooth/releases"><img src="https://img.shields.io/github/v/release/Abrahamism/smooth?style=for-the-badge&labelColor=0B1220&color=7DD3FC" alt="versión"></a>
  <img src="https://img.shields.io/badge/Windows-11-7DD3FC?style=for-the-badge&labelColor=0B1220" alt="Windows 11">
  <img src="https://img.shields.io/badge/Rust-nativo-7DD3FC?style=for-the-badge&labelColor=0B1220" alt="Rust nativo">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licencia-GPL--3.0-7DD3FC?style=for-the-badge&labelColor=0B1220" alt="GPL-3.0"></a>
</p>

<p align="center">
  <strong>
    <a href="#qué-es">Qué es</a> &nbsp;·&nbsp;
    <a href="#cambios-de-este-fork">Cambios del fork</a> &nbsp;·&nbsp;
    <a href="#capturas">Capturas</a> &nbsp;·&nbsp;
    <a href="#instalación">Instalación</a> &nbsp;·&nbsp;
    <a href="#límites-de-ia">Límites de IA</a> &nbsp;·&nbsp;
    <a href="#compilar">Compilar</a> &nbsp;·&nbsp;
    <a href="#créditos">Créditos</a>
  </strong>
</p>

<br>

Smooth reemplaza la barra de tareas, el menú de inicio, Alt+Tab y la configuración rápida de Windows 11. Es un solo
programa nativo escrito en Rust, dibujado por el compositor de Windows: sin motor de navegador, sin servicio en segundo
plano y sin cuenta.

Este repositorio es un fork de [fursonek/smooth](https://github.com/fursonek/smooth) basado en la versión **0.6.0**
(`f8599a8`), con cambios propios de interfaz, animaciones y límites de IA.

## Qué es

La **barra** tiene una isla por cosa: apps, fecha y clima, memoria, procesador, discos, red, límites de planes de IA,
actividad de GitHub, tiempo de pantalla y fondo de pantalla. Las islas y las apps se arrastran para ordenarlas; los iconos
crecen bajo el puntero y las ventanas muestran vistas previas en vivo que se pueden arrastrar a otra pantalla. La barra
puede ir arriba o abajo, ocultarse sola y salir al tocar el borde de la pantalla.

La **pill** del centro muestra lo que importa ahora: la música con su onda de sonido, un temporizador, el próximo evento,
una notificación, un cambio de volumen, la cámara o el micrófono en uso, o un código de inicio de sesión listo para copiar.
Al hacer clic se convierte en el panel de inicio.

**Start y búsqueda** se abren con la tecla Windows: apps, juegos de Steam, ajustes, archivos, cuentas, unos pocos comandos
(`timer 10`, `yt lo-fi`, `gh rust`) y la web. **Alt+Tab** muestra las ventanas en vivo; se escribe para filtrar y se salta
con un número. **Win+V** abre lo que copiaste: textos, enlaces, colores, archivos e imágenes, con búsqueda y favoritos.
Una **captura de pantalla** vuela a la pill y se puede arrastrar a un chat o a una carpeta, o editar antes de guardarla.

La **configuración rápida** reúne Wi‑Fi, Bluetooth, salida de sonido, volumen por app, brillo (también de monitores
externos), modo de energía, selector de color, luz nocturna y los iconos de la bandeja. Los colores siguen el fondo de
pantalla; hay tema claro y oscuro, control por teclado en todas partes y soporte para lectores de pantalla.

## Cambios de este fork

Versión **0.6.4**. Cada punto se explica abajo o en la sección correspondiente.

| Mejora | Cómo se usa | Qué resuelve |
|---|---|---|
| Notificaciones y capturas al instante | X en cada vista previa | Oculta la notificación o la captura al momento, sin esperar el tiempo configurado |
| Mensaje largo en desplazamiento | Ratón sobre la vista previa | El texto que no cabe se desplaza, como los títulos de música en la pill |
| Sin banner nativo duplicado | Automático con las vistas previas activas | También oculta las notificaciones de Windows con botones o imagen |
| Acciones de la campanita arriba | Mostrar todo y Borrar todo sobre la lista | Siguen a la vista aunque la lista sea larga; Borrar todo queda solo en el panel |
| Ajustes → Barra en dos grupos | Isla superior y barra por separado | Deja claro dónde vive cada isla; el interruptor de límites de IA controla su lugar real |
| Menú de Inicio completo | Clic derecho en Inicio | Configuración de Smooth, Administrador de tareas, Configuración de Windows y Terminal |
| Tooltips planos | Automático en la isla superior | Sin sombra, como la isla y la franja que la acompañan |
| Sin chip “Aplicado” | Automático | Todo se aplica al instante; el chip sobraba en Ajustes |
| Panel de inicio en tres partes | Campanita junto a la fecha; clic en la pill para el reproductor | Separa reloj y calendario, notificaciones y música en paneles dedicados |
| Pill compacta y reproductor | Icono de 40×40 sin música; panel de reproducción al hacer clic | Menos ruido en la barra y controles completos cuando hay algo sonando |
| Volumen en el reproductor | Barra inferior del panel de música | Sube o silencia el volumen de la app que suena sin abrir otro panel |
| Campanita de notificaciones | Punto de no leídos junto a la fecha; Win+N | Abre las notificaciones sin pasar por el panel de inicio completo |
| Paneles más compactos | Ancho y tipografía reducidos; 4 semanas de calendario por defecto | Más contenido útil en menos espacio; el calendario admite mes completo |
| Vistas previas flotantes | Configuración → Notificaciones | Notificaciones y capturas se muestran fuera de la barra; entran y salen deslizándose desde la posición elegida |
| Efecto genie al minimizar y restaurar | Clic en el icono de una app activa o minimizada | La ventana se encoge hacia su icono y vuelve desde él con una animación fluida |
| Animación de apertura y cierre de paneles | Automática al abrir o cerrar paneles y tarjetas | Los paneles propios salen de su icono, vuelven a él o se abren con un leve rebote |
| Sin banners duplicados | Automático mientras *Mostrar vistas previas* o *No molestar* estén activos | Oculta el banner nativo de Windows para que cada notificación aparezca una sola vez |
| Límites de IA en vivo | Configuración → Límites de IA | Lee los límites de Claude y OpenCode / OpenChamber con las credenciales locales |
| Isla superior fija | Configuración → Barra → Isla arriba | Pill, estado, bandeja e IA comparten una cápsula fija arriba; la barra inferior queda para las apps |
| Otras pantallas solo apps | Automático con la barra en todas las pantallas | La pill, el reloj, la bandeja y los límites de IA viven solo en la pantalla principal |
| Iconos anclados al arrancar | Automático | Vuelven aunque Smooth abra después que las apps que los tienen |
| Sin botones fantasma | Automático | Las ventanas provisionales sin tamaño (p. ej. “Elegir una aplicación”) no ocupan un sitio en la barra |
| Flyouts de bandeja junto a su barra | Automático | Paneles emergentes como PowerToys Quick Access o Nextcloud se colocan bajo la isla superior (o junto al icono en la barra); ventanas normales y menús nativos no se mueven |
| Ajustes rediseñados | Icono de Ajustes del menú de la isla | Sidebar con búsqueda Ctrl+K, secciones, descripciones y tarjetas agrupadas; nuevo logo e icono |
| Icono de Inicio de Windows | Barra inferior | Reemplaza los cuatro puntos por el logo de Windows |
| Notificaciones que no vuelven | Automático | Lo descartado o limpiado no reaparece al reabrir el panel ni tras reiniciar Smooth |
| Iconos de bandeja tras reiniciar Explorer | Automático | Los programas recuperan sus iconos con un segundo aviso si pierden el primero |
| Traducciones | 15 idiomas | Textos nuevos traducidos en todos los idiomas que ya trae Smooth |

Las animaciones respetan la opción de Windows de mostrar poco movimiento. Si la captura de ventana o el overlay fallan,
minimizar y restaurar ocurre de forma normal. Al restaurar, una copia completa de la ventana cubre todo el marco antes de
mostrar la ventana real, para que no se vea una franja sin pintar.

## Capturas

![Barra de Smooth: límites de IA, pill, apps y estado](docs/images/banner.png)

| Panel de fecha y hora | Centro de notificaciones |
|---|---|
| ![Calendario y eventos del día](docs/images/clock.png) | ![Notificaciones, recortes y pendientes](docs/images/notifications.png) |

![Reproductor con control de volumen de la app que suena](docs/images/player.png)

![Límites de IA con el interruptor de OpenCode](docs/images/settings-ai.png)

![Vista previa flotante de una captura de pantalla](docs/images/shot-preview.png)

## Requisitos

- Windows 11 en x64.
- Para compilar: [Rust](https://rustup.rs) 1.90 o superior y las herramientas de compilación de C++ de Visual Studio.

## Instalación

Descarga `smooth.exe` desde el [último release](https://github.com/Abrahamism/smooth/releases/latest). Es un solo archivo:

```bash
smooth.exe --try        # junto a la barra de tareas de Windows, sin tomar atajos
smooth.exe              # modo normal
smooth.exe --install    # lo copia a tus programas, con acceso directo
```

`--quit` lo cierra y `--uninstall` (o *Aplicaciones instaladas* en Windows) lo quita junto con todo lo que agregó.
Los ajustes, pendientes y lo demás viven en `%LOCALAPPDATA%\Smooth`; `config.toml` se puede editar a mano. No se borran
si no lo pides.

El archivo no está firmado, así que Windows puede avisar la primera vez. Las **actualizaciones** llegan desde solas: cuando
hay una versión nueva, la pill lo avisa, un clic muestra las novedades y *Actualizar ahora* la instala. Si la versión nueva
no arranca, vuelve la anterior. *Configuración → Acerca de* tiene un interruptor para dejar de buscar.

## Atajos

| Teclas | Acción |
|---|---|
| <kbd>Win</kbd> o <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Start y búsqueda |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | Esa app de la barra; con <kbd>Shift</kbd>, una ventana nueva |
| <kbd>Win</kbd>+<kbd>A</kbd> | Configuración rápida |
| <kbd>Win</kbd>+<kbd>N</kbd> | Notificaciones en el panel de inicio |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | Volumen de cada app y salida de sonido |
| <kbd>Win</kbd>+<kbd>B</kbd> | Enfoca el primer icono de la bandeja en la configuración rápida |
| <kbd>Win</kbd>+<kbd>V</kbd> | Lo que copiaste; <kbd>Ctrl</kbd>+<kbd>Enter</kbd> copia sin pegar, <kbd>Ctrl</kbd>+<kbd>P</kbd> lo conserva |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | Ventanas |
| Clic central en una app | Nueva ventana; se puede cambiar en *Configuración → Barra → Apps* |
| Arrastrar la vista previa de una ventana | Mueve la ventana ahí, también a otra pantalla; <kbd>Esc</kbd> la devuelve |

Cada uno se puede devolver a Windows desde la configuración. Con *Configuración → Barra → Paneles flotantes* los paneles
se abren encima de la barra sin mover sus iconos; si la barra está arriba, se abren debajo.

## Límites de IA

Los límites de los planes aparecen como una marca pequeña en la barra: un anillo por cuenta que se vacía según el uso y
se queda callado hasta que queda poco. Un clic muestra cuánto queda de cada límite, cuándo se reinicia y si alcanzará a
este ritmo.

Los números salen de lo que otros programas guardan en la computadora:

- **Claude** y **Claude Code**, con las credenciales locales de la app.
- **OpenCode / OpenChamber**, con la credencial OAuth de `opencode.db` o `auth.json`, o la variable `OPENCODE_API_KEY`.
  El interruptor aparece como *OpenCode* en Configuración → Límites de IA.
- **Codex**, de forma opcional, desde sus sesiones locales.
- **Archivos o direcciones propias**, con *Configuración → Límites de IA → Otro origen*.

Las lecturas en vivo de Claude y OpenCode se guardan en caché durante 5 minutos. Smooth nunca inicia sesión en esas
cuentas. El formato propio acepta un archivo JSON o una dirección `https://`:

```json
{
  "name": "Presupuesto",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` es un porcentaje salvo que venga con `of`. `resets_at` es una fecha o segundos Unix; `minutes` es cuánto dura el
límite, y ambos se pueden omitir. Para varias cuentas, pasa una lista o `{"accounts": [...]}`. El archivo se vuelve a leer
cada pocos minutos.

## Compilar

```bash
cargo build --release
```

El binario queda en `target\release\smooth.exe`. Para las pruebas y verificaciones que corre la integración continua:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked --keep-going
cargo test --workspace --locked
```

## Privacidad

No hay telemetría ni cuenta. Lo único que está encendido desde el principio, y se puede apagar en *Configuración → Acerca
de*, es la consulta a GitHub unas pocas veces al día para ver si hay una versión nueva. Todo lo demás habla con la red solo
cuando lo activas:

| Función | Qué envía | Destino |
|---|---|---|
| Versiones nuevas | nada tuyo ni de tu equipo | [GitHub](https://github.com/Abrahamism/smooth/releases) |
| Clima | el texto que escribes para buscar tu ciudad y sus coordenadas | [Open-Meteo](https://open-meteo.com) |
| Actividad de GitHub | tu página pública de contribuciones, al escribir un usuario | GitHub |
| Calendarios | las direcciones `.ics` que agregues | esos servidores |
| Límites de IA propios | las direcciones `https://` que agregues | esos servidores |

Los códigos de inicio de sesión se detectan en las notificaciones del sistema, no salen de la computadora y no se escriben
en disco salvo que se conserven. La lista del portapapeles, con imágenes incluidas, es una carpeta local; se puede apagar y
omite lo que los gestores de contraseñas marcan como privado.

## Código

| Ruta | Responsabilidad |
|---|---|
| [`crates/motion`](crates/motion) | Resortes que se pueden interrumpir en cualquier momento |
| [`crates/shapes`](crates/shapes) | Colores, paletas a partir del fondo de pantalla y rectángulos |
| [`crates/compose`](crates/compose) | Vidrio, sombras, texto y resortes sobre el compositor de Windows |
| [`crates/core`](crates/core) | Todo lo que se decide sin Windows; con pruebas unitarias |
| [`crates/platform`](crates/platform) | Ventanas, sonido, medios, notificaciones, red y barra de tareas |
| [`crates/shell`](crates/shell) | El programa |

[docs/DESIGN.md](docs/DESIGN.md) explica cómo funciona y por qué. [CONTRIBUTING.md](CONTRIBUTING.md) dice cómo cambiarlo.

## Créditos

Smooth original es de [fursonek](https://github.com/fursonek/smooth) y sus contribuyentes. Este fork mantiene esa base y
agrega los cambios descritos arriba. El programa es software libre bajo la [GNU GPL, versión 3](LICENSE); `motion`,
`shapes` y `compose` se pueden usar en cualquier proyecto bajo MIT o Apache 2.0. El clima es de
[Open-Meteo](https://open-meteo.com), CC BY 4.0.

Smooth es un proyecto independiente, sin afiliación ni respaldo de Microsoft. Windows es una marca registrada de
Microsoft.
