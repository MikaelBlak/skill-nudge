FROM python:3.12
RUN apt-get update && apt-get install -y build-essential git curl vim
COPY . /app
WORKDIR /app
RUN pip install -r requirements.txt
CMD ["python", "app.py"]
