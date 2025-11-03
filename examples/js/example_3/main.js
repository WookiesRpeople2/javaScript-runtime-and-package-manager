const res = await fetch("https://jsonplaceholder.typicode.com/todos/1");

if (!res.ok) {
  console.error("this is not ok");
}

const json = await res.json();

console.log("json", json, "Status ", res.status);

const res1 = await fetch("https://jsonplaceholder.typicode.com/posts", {
  method: "POST",
  body: JSON.stringify({
    title: 'foo',
    body: 'bar',
    userId: 1,
  }),
  headers: {
    'Content-type': 'application/json; charset=UTF-8',
  },
});

if (!res1.ok) {
  console.error("this is not ok");
}

const json1 = await res1.json();

console.log("json1", json1, " Status ", res1.status);
