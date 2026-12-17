import express from 'express';
import { db } from './db.js';
const app = express();
app.get('/login', async (req, res) => {
  const rows = await db.query("SELECT * FROM users WHERE name = '" + req.query.user + "' AND password = '" + req.query.pass + "'");
  if (rows.length) { res.cookie('user', req.query.user); res.send('welcome'); } else res.send('no');
});
app.listen(80);
