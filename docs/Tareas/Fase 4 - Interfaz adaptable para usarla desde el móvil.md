---
Nombre: Fase 4 - Interfaz adaptable para usarla desde el móvil
Estado: Planificando
Resumen: 'Adaptar la ventana de titan-agent a pantallas estrechas y al dedo, para usarla desde el móvil con las aplicaciones remotas de titan-ssh. Sustituye al plugin que iba a repetir la interfaz en Android. Se hace después de la 0.10.0.'
Decisiones: '[[ADR-0023 Rust con GPUI y móvil por las apps remotas de titan-ssh]], aceptada por el usuario el 2026-12-17. Las notificaciones van aparte, en [[Plugin de titan-ssh para las notificaciones]].'
Bloqueada: ["[[Desplazamiento, columna ajustable, menús y campo de texto]]"]
Fecha de creación: 2026-11-14T15:28:51+01:00
Última modificación: 2026-12-17T09:20:00+01:00
---

# Fase 4 - Interfaz adaptable para usarla desde el móvil

## Objetivo

Usar titan-agent desde el móvil abriendo su ventana con las aplicaciones remotas
de titan-ssh ([[Decisiones/ADR-0023 Rust con GPUI y móvil por las apps remotas de titan-ssh|ADR-0023]]).
En el emulador de titan-ssh, esa ventana mide unos 450 px de ancho.

Hasta el 2026-12-17 esta tarea era un plugin de titan-ssh con el árbol, el
terminal y el monitor.

Está bloqueada por la tarea que reúne la PR de la 0.10.0, porque toca las mismas
vistas.

## Antes de diseñar

Con titan-agent tal como está, desde el móvil:

- [ ] **Deslizar desplaza** la lista y la conversación. En el móvil, deslizar se
  envía como rueda, y GPUI ignoraba la rueda que inyectaba el agente de titan-ssh.
  El arreglo está en el `main` de titan-ssh desde el 2026-12-16, pendiente de la
  prueba del usuario, y necesita el agente actualizado en el equipo.
- [ ] **Escribir** en el campo con el teclado del móvil, con acentos.
- [ ] **Fluidez**, por Wi-Fi y con datos móviles.

## Propuesta de partida

Mirada sobre el código de la 0.10.0; el diseño se acuerda con el usuario en una
decisión visual.

1. **Una vista cada vez** por debajo de unos 700 px: lista → conversación →
   detalle, con un botón para volver. Hoy la lista ocupa al menos 240 px.
2. **Sin anchos fijos que no quepan**: peticiones del chat (560 px), nueva sesión
   (420), monitor (440) y las columnas del resumen.
3. **Para el dedo**: zonas de toque más grandes y nada que solo aparezca al pasar
   el ratón, como los botones de la lista.
4. **Monitor**: el grafo y los carriles, solo en pantallas anchas; en el móvil, una
   vista simple.

## Criterios de finalización

- Las comprobaciones previas están hechas.
- Hay una decisión visual aceptada para la ventana estrecha.
- A 450 px de ancho se puede elegir una sesión, leerla, escribir, responder
  permisos y preguntas, y lanzar una sesión nueva, sin nada cortado.
- La ventana ancha no cambia.
- El kit de demo tiene escenas a ese ancho.
- El usuario lo da por bueno en su móvil.

## Verificación

## Resultado
