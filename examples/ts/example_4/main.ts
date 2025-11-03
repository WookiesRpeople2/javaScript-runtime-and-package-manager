type TypeReturn = {
    title: string,
    body: string,
    userId: number,
}


(async ()=>{
  const res = await fetch("https://jsonplaceholder.typicode.com/todos/1");

  if (!res.ok) {
    console.error("this is not ok");
  }

  const json: TypeReturn = await res.json();

  console.log("json", json, "Status ", res.status);
})();


(async ()=>{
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

  const json1: TypeReturn = await res1.json();

  console.log("json1", json1, " Status ", res1.status);
})();


