import fs from "fs";

const path = "./log.txt";
try {
  const contents = await fs.readFile(path);
  console.log("Read from a file", contents);
} catch (err) {
  console.error("Unable to read file", path, err);
}

await fs.writeFile(path, "I can write to a file.");
const contents = await fs.readFile(path);
console.log("Read from a file", path, "contents:", contents);
console.log("Removing file", path);
fs.removeFile(path);
console.log("File removed");
