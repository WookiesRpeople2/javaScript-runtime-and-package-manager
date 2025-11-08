const { add } = require("./lib");
const https = require('https');


async function checkForLatestVersion() {
  return new Promise((resolve, reject) => {
    https
      .get(
        'https://registry.npmjs.org/-/package/create-react-app/dist-tags',
        res => {
          if (res.statusCode === 200) {
            let body = '';
            res.on('data', data => (body += data));
            res.on('end', () => {
              resolve(JSON.parse(body).latest);
            });
          } else {
            reject(new Error(`Request failed with status ${res.statusCode}`));
          }
        }
      )
      .on('error', reject);
  });
}


console.log("hello");
console.log(add(15, 15));
checkForLatestVersion()
  .then(v => console.log("Latest CRA version:", v))
  .catch(err => console.error("Failed to fetch version:", err));


