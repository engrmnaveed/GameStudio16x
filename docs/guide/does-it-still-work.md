# Does it still work?

**Playtests** shows whether the game still does what its playtests say it should.

A **playtest** is a file in the project that plays the game by itself. It taps and presses at set frames,
then checks that what must be true is true. It can also say that a frame must look the same as a
**reference picture**: a picture of that frame, kept in the project.

![A short clip: all seven playtests pass. A colour is changed and four fail. The playtest hamlet is opened and its reference picture, what the game draws now and the difference are compared with the flip button.](clips/playtest-fails.gif)

*Recorded answers: a colour changed in River Town's `prefabs/house.toml`. The change is played back from a
recording. [What happens, in words](clips/playtest-fails.txt).*

## When they run

The studio runs every playtest when you open a project and again after each change to its files. While the
result on screen is older than the files, it says so. **Run all** runs them again whenever you like.

## The cards

![Playtests with seven cards, all passed, each with its name, state hash, number of frames and of things expected, and a picture where the playtest keeps one.](images/playtests.png)

*Recorded answers: River Town as it is.*

Each playtest has a card: **passed** or **failed**, its **state hash**, how many frames it ran, how many
things it expects, and a picture if it keeps one. The failed ones come first. The line at the top says the
whole result, such as `7 of 7 pass · ran in 96 ms`.

The state hash is a short code of everything in the game at the end of the run. River Town's `town`
playtest ends in `7641be113609588e`. Run it again on the same files and it gives the same code. A different
code means the game ended differently.

## One playtest

Click a card. Its details lead with what it found (its problems, and its pictures with the difference), and
end with its facts: file, scene, seed (the starting number for anything random), frames, how many things it
expects and its state hash. The arrow keys move between the cards. These buttons come first:

- **Run this playtest** runs it alone.
- **Watch in Live view** [plays it in the window](see-the-game-run.md#replay-a-playtest).
- **See the world at its last frame** opens [World](why-did-the-game-do-that.md) there.
- **Ask the agent about this playtest** opens [Agent](work-with-your-agent.md) with it pointed at. A
  picture that differs has its own **Ask the agent about this difference**.

When a playtest fails while changed files wait for your review, it says so, and **Review the changes** opens
[Changes](review-what-changed.md), where each change has the playtests before and after it.

**Close** or the `Esc` key closes it.

## What broke, in pictures

When a picture differs, you see three of them at one size.

![The playtest hamlet, failed. The engine's message says that 10,777 of 518,400 pixels differ. Below, the reference picture with cream houses, what the game draws now with magenta walls, and the difference marked in red.](images/playtests-compare.png)

*Recorded answers: the changed colour.*

- **Reference** is the picture kept in the project.
- **Now** is what the game draws today.
- **Difference** marks the pixels that changed in red.

Above them is the count, such as `10,777 of 518,400 pixels differ (allowed: 0)`. **Flip Reference and Now**
swaps the first two in place, so your eye catches what moved or changed.

The problems the engine reported for this playtest are listed above the pictures, in its words, with its
hints. A hint may name a command of the engine.

## If the change is what you wanted

The studio does not accept new pictures. It has no button for it. If the new picture is right, you or your
agent update the reference with the engine, as the hint says, for example:

```bash
rwgpu test --filter hamlet --update-refs
```

Run it in the project's folder. Look at the difference first.

## Good to know

- When a playtest cannot load, for example because of an error in the project, its card says "did not
  load". The reasons are at the top, under **Problems outside any playtest**.
- To draw the new pictures and differences, the engine writes them into the project's `out/tests/` folder.
  That folder is the engine's. The studio reads it and never writes there.

---

Next: [Why did the game do that?](why-did-the-game-do-that.md) · [Guide](README.md)
