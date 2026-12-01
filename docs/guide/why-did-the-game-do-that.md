# Why did the game do that?

**World** shows one moment of a run: a picture of it, everything that exists in it, and what happened up to
then, with the engine's reasons.

![A short clip: in World, a house on the picture is pointed at and clicked and its properties appear. Then the Events tab is opened and filtered to what was skipped, each with the reason.](clips/pick-in-world.gif)

*Recorded answers: the last frame of River Town's playtest `hamlet`.
[What happens, in words](clips/pick-in-world.txt).*

## Choose the moment

At the top:

- **A playtest**, whose taps and keys drive the game, or **the start of the main scene**, with no input.
- **Frame**, the step of the game's clock. Leave it empty for the playtest's last frame, or for the start.
- **‹** and **›** step one frame back or forward.

The line beside the title says the frame, the state hash, how many entities there are and how long the
engine took.

## Pick a thing

![World at frame 71 of the playtest hamlet. A house is outlined in the picture and labelled #27 (house). On the right the list of entities with that house selected, and its properties: position, cell, footprint and cells.](images/world.png)

*Recorded answers: the last frame of `hamlet`. The house `#27` was clicked.*

Point at the picture and the studio names what is there. Click, and it is outlined and selected, and its
properties appear on the right, as the engine gave them. An **entity** is one thing in the game's world: a
house, a road, a button.

You can also pick from the list under **Entities**, and filter it by name, kind or place. An entity marked
**off** is switched off at this moment. **Ask the agent about this entity**, beside its properties, opens
[Agent](work-with-your-agent.md) with the moment and the entity pointed at.

The picture knows where things are drawn only as rectangles. Where they overlap, a click picks the smallest
one under the pointer that can mostly be seen, which may not be the one you meant. The list reaches every
entity.

## What happened, and what did not

![World's Events tab, filtered to skipped: each line says what was not done, at which frame, and why, for example that the tool chosen was road, so a house was not placed.](images/world-events.png)

*Recorded answers: the same moment. Each line is the engine's reason.*

Open **Events** for the log up to this frame, oldest first. The buttons above it count each kind, such as
`tap`, `spawned` or `skipped`. Click one to see only that kind. `skipped` is something that did not happen,
with the reason. Here, a tap did not place a house because the tool chosen was the road:

```text
'town'.tool == "house" does not hold (tool is "road")
```

Click an event about one entity to select it. A long log shows its first 300 lines. **Show more** or **Show
all** gets the rest.

## Everything else

**More** holds what else the engine says about the moment, such as the seed and the camera.

World asks again when the project's files change.

---

Next: [Work with your agent](work-with-your-agent.md) · [Guide](README.md)
